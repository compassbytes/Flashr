#[allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    dead_code,
    clippy::all
)]
pub mod Microsoft {
    pub mod Web {
        pub mod WebView2 {
            pub mod Win32 {
                mod windows_core {
                    // Flashr: geen WebView2Loader.dll naast de exe; de loader zit in de exe
                    // en wordt bij de eerste aanroep geladen (zie crate::loader).
                    macro_rules! link_webview2 {
                        ($library:literal $abi:literal fn $name:ident ( $($arg:ident : $ty:ty),* $(,)? ) -> $ret:ty) => (
                            #[allow(non_snake_case, clippy::missing_safety_doc)]
                            pub unsafe fn $name($($arg: $ty),*) -> ::windows_core::HRESULT {
                                type F = unsafe extern $abi fn($($ty),*) -> ::windows_core::HRESULT;
                                match $crate::loader::proc(concat!(stringify!($name), "\0")) {
                                    Some(p) => {
                                        let f: F = core::mem::transmute(p);
                                        f($($arg),*)
                                    }
                                    // ERROR_MOD_NOT_FOUND
                                    None => ::windows_core::HRESULT(0x8007007Eu32 as i32),
                                }
                            }
                        )
                    }

                    pub(crate) use ::windows_core::*;
                    pub(crate) use link_webview2 as link;
                }

                include!("bindings.rs");
            }
        }
    }
}

pub mod declared_interfaces;
pub mod loader;

#[cfg(test)]
mod test {
    use windows_core::w;

    use crate::Microsoft::Web::WebView2::Win32::*;

    #[test]
    fn compare_eq() {
        let mut result = 1;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.0"), &mut result) }.unwrap();
        assert_eq!(0, result);
    }

    #[test]
    fn compare_lt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(-1, result);
    }

    #[test]
    fn compare_gt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("2.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(1, result);
    }
}
