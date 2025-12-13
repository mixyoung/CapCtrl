//! Windows
//!
//! 包含与 Windows API 相关的实用工具函数，例如权限管理和进程操作。

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_NOT_ALL_ASSIGNED, HANDLE, HWND, LUID,
};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{
    VirtualAllocEx, VirtualFree, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE,
};
use windows::Win32::System::Threading::{
    CreateRemoteThread, GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_CREATE_THREAD,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_WRITE,
};
use windows::Win32::System::Wow64::IsWow64Process;
use windows::Win32::UI::WindowsAndMessaging::WINDOW_DISPLAY_AFFINITY;

use std::ffi::c_void;
use std::mem;

/// 进程架构
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ProcessArch {
    X86,
    X64,
}

/// 获取目标进程的体系结构 (x86/x64)
///
/// # 参数
/// * `pid` - 目标进程的 ID
///
/// # 返回值
/// 返回 `Option<ProcessArch>`
pub fn get_process_arch(pid: u32) -> Option<ProcessArch> {
    // 仅当此程序是64位时，才需要检查目标进程是否为32位 (Wow64)
    #[cfg(target_arch = "x86_64")]
    {
        if pid == 0 {
            return None;
        }
        unsafe {
            let process_handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(handle) if !handle.is_invalid() => handle,
                _ => return None, // 无法打开进程，可能是权限不足
            };

            let mut is_wow64: BOOL = BOOL(0);
            let result = IsWow64Process(process_handle, &mut is_wow64);
            CloseHandle(process_handle);

            if result.as_bool() {
                if is_wow64.as_bool() {
                    Some(ProcessArch::X86) // 64位系统上的32位进程
                } else {
                    Some(ProcessArch::X64) // 64位系统上的64位进程
                }
            } else {
                None // API 调用失败
            }
        }
    }
    // 如果此程序是32位，那么它只能在32位系统或64位系统的Wow64模式下运行，
    // 在这两种情况下，它能操作的其他进程也都是32位的。
    #[cfg(target_arch = "x86")]
    {
        Some(ProcessArch::X86)
    }
}

/// 尝试为当前进程启用 SeDebugPrivilege
///
/// 这是执行跨进程内存操作（如注入）前的重要步骤，
/// 尤其当目标进程是其他用户或系统服务时。
pub fn enable_debug_privilege() -> Result<(), String> {
    const SE_DEBUG_NAME: &str = "SeDebugPrivilege";
    let privilege_name_utf16: Vec<u16> = SE_DEBUG_NAME.encode_utf16().chain(Some(0)).collect();

    unsafe {
        let mut h_token: HANDLE = HANDLE::default();
        if !OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut h_token,
        )
        .as_bool()
        {
            return Err(format!(
                "OpenProcessToken failed. Error: {:?}",
                GetLastError()
            ));
        }
        // 确保句柄在使用后被关闭
        let _guard = scopeguard::guard(h_token, |h| {
            CloseHandle(h);
        });

        let mut luid: LUID = LUID::default();
        if !LookupPrivilegeValueW(None, PCWSTR(privilege_name_utf16.as_ptr()), &mut luid).as_bool()
        {
            return Err(format!(
                "LookupPrivilegeValueW failed. Error: {:?}",
                GetLastError()
            ));
        }

        let mut tp: TOKEN_PRIVILEGES = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            ..Default::default()
        };
        tp.Privileges[0].Luid = luid;
        tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;

        if !AdjustTokenPrivileges(*_guard, false, Some(&tp), 0, None, None).as_bool() {
            return Err(format!(
                "AdjustTokenPrivileges failed. Error: {:?}",
                GetLastError()
            ));
        }

        if GetLastError() == ERROR_NOT_ALL_ASSIGNED {
            return Err(
                "The token does not have the specified privilege. Try running as administrator."
                    .to_string(),
            );
        }

        Ok(())
    }
}

/// 通过代码注入，跨进程设置窗口的显示亲和性 (仅限同架构)
///
/// # 参数
/// * `pid` - 目标进程ID
/// * `hwnd` - 目标窗口句柄
/// * `affinity` - 要设置的亲和性值
///
/// # 返回值
/// 成功或失败的 Result
pub fn set_affinity_via_injection(
    pid: u32,
    hwnd: isize,
    affinity: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        // 1. 获取 SetWindowDisplayAffinity 函数在 user32.dll 中的地址
        // 在大多数情况下，同一个系统启动后，user32.dll 在所有同架构进程中的基地址是相同的
        let user32_module = GetModuleHandleW(PCWSTR::from_raw(
            "user32.dll\0".encode_utf16().collect::<Vec<u16>>().as_ptr(),
        ))?;
        let set_affinity_ptr = GetProcAddress(user32_module, "SetWindowDisplayAffinity".as_bytes())
            .ok_or("Could not find SetWindowDisplayAffinity address in user32.dll")?
            as usize;

        // 定义注入的 Shellcode 和其参数结构体
        #[cfg(target_arch = "x86_64")]
        let shellcode: &[u8] = &[
            0x48, 0x8B, 0x49, 0x08, // mov rcx, [rcx+8]  ; 1st arg: HWND
            0x8B, 0x51, 0x10, // mov edx, [rcx+10] ; 2nd arg: aaffiinnity
            0x48, 0x83, 0xEC, 0x28, // sub rsp, 28h      ; shadow space
            0x48, 0x8B, 0x01, // mov rax, [rcx]    ; function address
            0xFF, 0xD0, // call rax
            0x48, 0x83, 0xC4, 0x28, // add rsp, 28h
            0x31, 0xC0, // xor eax, eax
            0xC3, // ret
        ];

        #[cfg(target_arch = "x86")]
        let shellcode: &[u8] = &[
            0x8B, 0x44, 0x24, 0x04, // mov eax, [esp+4]    ; EAX = &params
            0xFF, 0x70, 0x08, // push dword ptr [eax+8]  ; push affinity
            0xFF, 0x70, 0x04, // push dword ptr [eax+4]  ; push hwnd
            0x8B, 0x00, // mov eax, [eax]        ; EAX = pfnSetWindowDisplayAffinity
            0xFF, 0xD0, // call eax
            0x31, 0xC0, // xor eax, eax          ; return 0
            0xC2, 0x04, 0x00, // ret 4
        ];

        #[repr(C)]
        struct ShellcodeParams {
            pfn: usize,
            hwnd: HWND,
            affinity: WINDOW_DISPLAY_AFFINITY,
        }

        let params = ShellcodeParams {
            pfn: set_affinity_ptr,
            hwnd: HWND(hwnd),
            affinity: WINDOW_DISPLAY_AFFINITY(affinity),
        };

        // 2. 打开目标进程，获取句柄
        let h_process = OpenProcess(
            PROCESS_CREATE_THREAD | PROCESS_VM_OPERATION | PROCESS_VM_WRITE,
            false,
            pid,
        )?;
        let h_process_guard = scopeguard::guard(h_process, |h| {
            CloseHandle(h);
        });

        // 3. 在目标进程中分配内存
        let params_size = mem::size_of::<ShellcodeParams>();
        let code_size = shellcode.len();
        let total_size = code_size + params_size;

        let remote_mem = VirtualAllocEx(
            *h_process_guard,
            None,
            total_size,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        );
        if remote_mem.is_null() {
            return Err("VirtualAllocEx failed".into());
        }
        let remote_mem_guard = scopeguard::guard((remote_mem, *h_process_guard), |(mem, _h)| {
            VirtualFree(mem, 0, MEM_RELEASE);
        });

        // 4. 将 shellcode 和参数写入目标进程内存
        let remote_code_ptr = remote_mem;
        let remote_params_ptr = remote_code_ptr.map(|p| p.add(code_size));

        let mut bytes_written = 0;
        WriteProcessMemory(
            *h_process_guard,
            remote_code_ptr,
            shellcode.as_ptr() as *const c_void,
            code_size,
            Some(&mut bytes_written),
        )?;
        if bytes_written != code_size {
            return Err("Failed to write shellcode".into());
        }

        WriteProcessMemory(
            *h_process_guard,
            remote_params_ptr,
            &params as *const _ as *const c_void,
            params_size,
            Some(&mut bytes_written),
        )?;
        if bytes_written != params_size {
            return Err("Failed to write params".into());
        }

        // 5. 创建远程线程执行 shellcode
        let h_thread = CreateRemoteThread(
            *h_process_guard,
            None,
            0,
            Some(std::mem::transmute(remote_code_ptr)),
            Some(remote_params_ptr),
            0,
            None,
        )?;
        CloseHandle(h_thread); // 启动后即可关闭句柄，无需等待

        // 释放guard，因为操作已成功，远程内存将由目标进程管理
        scopeguard::ScopeGuard::into_inner(remote_mem_guard);
    }
    Ok(())
}
