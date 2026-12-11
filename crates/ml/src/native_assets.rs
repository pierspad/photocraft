//! Pinned native runtime assets from the publishers on PyPI. Wheel archives are only containers; no Python is used.
pub(crate) struct NativeAsset {
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub entry: &'static str,
    pub file_name: &'static str,
    pub file_sha256: &'static str,
    pub file_size: u64,
}
const LINUX_X86_64_CORE: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/a3/81/55845186c20cba59f614991f4065dea148e48eeb9749893768c85ce64327/onnxruntime-1.32.0-cp312-cp312-manylinux_2_28_x86_64.whl",
    size: 27780211,
    sha256: "99e1074c4b2197accd5073052a465361be17b89c093b8ffb6e6bd8f986c52df8",
    entry: "onnxruntime/capi/libonnxruntime.so.1.32.0",
    file_name: "libonnxruntime.so.1.32.0",
    file_sha256: "6c1585d1bbf45b0712ea4a21b705c5fcb4ba04ff2e30f1fbf81a49faf658638f",
    file_size: 34824680,
};
const LINUX_X86_64_GPU: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/98/57/656e7b4071d754674fc9f749bcd9dc0229efc685b084ca71932a34d7cad4/onnxruntime_ep_webgpu-0.6.0-py3-none-manylinux_2_28_x86_64.whl",
    size: 7244584,
    sha256: "791d991f2779ae23cdd273d4689413e798080cfa4b736012ec53da8cd14a7c79",
    entry: "onnxruntime_ep_webgpu/libonnxruntime_providers_webgpu.so",
    file_name: "libonnxruntime_providers_webgpu.so",
    file_sha256: "5b711b9dcececc2d08ffb33d3847df4c7d24804c2d1ff93aa26d2d11891c9916",
    file_size: 17387560,
};
const LINUX_AARCH64_CORE: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/4a/8f/1e43fb994513c7c7a9c6965272ef89d963c1bd4080993a6267bf913701d1/onnxruntime-1.32.0-cp312-cp312-manylinux_2_28_aarch64.whl",
    size: 23196724,
    sha256: "e36c187006e7a7c8b8d6d57f1a209dd63f52430dca6c282b177718ad6b841054",
    entry: "onnxruntime/capi/libonnxruntime.so.1.32.0",
    file_name: "libonnxruntime.so.1.32.0",
    file_sha256: "49852228a93995158b2a813d4df487d47a1b76b0eaa894507ef49e91b6d7954a",
    file_size: 27165936,
};
const LINUX_AARCH64_GPU: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/0b/03/9386f307447c5805774f8a870bd1eb0e853db0848a3213d419e17f6f113c/onnxruntime_ep_webgpu-0.6.0-py3-none-manylinux_2_28_aarch64.whl",
    size: 6404194,
    sha256: "974d8d2cdc280bdb962ef19a306e5bd98ed17bfdfd40c8f540010fb48283740a",
    entry: "onnxruntime_ep_webgpu/libonnxruntime_providers_webgpu.so",
    file_name: "libonnxruntime_providers_webgpu.so",
    file_sha256: "f883094e682f385177cc1ff536005166d18dea8647daeb3d4ae0d030f0fce659",
    file_size: 14778272,
};
const WINDOWS_X86_64_CORE: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/a9/3e/27039badc39a1b01628b6b40b1ff1bf4a886e6dfb2f311c483606b7c86f7/onnxruntime-1.32.0-cp312-cp312-win_amd64.whl",
    size: 16698767,
    sha256: "efe7456952c243a05a53d5b8732953625144642c2f3989094277f6217f0c0c40",
    entry: "onnxruntime/capi/onnxruntime.dll",
    file_name: "onnxruntime.dll",
    file_sha256: "443c0065fcdba17618ddef05050308f4b471893c5c7da0337d6957c9073ad8a7",
    file_size: 22668640,
};
const WINDOWS_X86_64_GPU: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/0e/12/25312b2220bdf969a6cdc937e0faad9d6456cadbd602e88bced36f1011af/onnxruntime_ep_webgpu-0.6.0-py3-none-win_amd64.whl",
    size: 18122790,
    sha256: "00853e242f74f4b9072e1620bce9222547c2f988265eb674b5749680c8d62fb9",
    entry: "onnxruntime_ep_webgpu/onnxruntime_providers_webgpu.dll",
    file_name: "onnxruntime_providers_webgpu.dll",
    file_sha256: "6bf102c322d6bad5b1b5a04b0b0c3d43191f70f428ad1d6b4c43719674fc57d9",
    file_size: 14026040,
};
const WINDOWS_AARCH64_CORE: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/5d/e1/2ee4e15cebe7c2868e1d9ef391450db0951e6bbb2f01b2eb926722e19397/onnxruntime-1.32.0-cp312-cp312-win_arm64.whl",
    size: 16030610,
    sha256: "64d394c69d561af3efd4d4f49dcac8f11d0ce135a20701c16d53b74056cd4cf8",
    entry: "onnxruntime/capi/onnxruntime.dll",
    file_name: "onnxruntime.dll",
    file_sha256: "a5c1951a7d495fa0c22a0865fe36981fe67f9d5dc7ba3893c20fa7266dd1e994",
    file_size: 20798776,
};
const WINDOWS_AARCH64_GPU: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/22/bf/4633c7635bdc690ac881ac6a7ae56975721753aad3742d2b5a750d77575f/onnxruntime_ep_webgpu-0.6.0-py3-none-win_arm64.whl",
    size: 18903622,
    sha256: "f7a32f04edd5cb9d2b43f60f64d6f186ac93f32029b066f243c04b6e4bac24a3",
    entry: "onnxruntime_ep_webgpu/onnxruntime_providers_webgpu.dll",
    file_name: "onnxruntime_providers_webgpu.dll",
    file_sha256: "1a8d55c7141c6588472ccd073c27fb238ce9934954da4238979c1542adf6a94d",
    file_size: 14544224,
};
const MACOS_AARCH64_CORE: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/6f/a4/480cd367bc135dd9951c89d461cc6af6be9302cd2ce91e231f6cb0e7ee1b/onnxruntime-1.32.0-cp312-cp312-macosx_14_0_arm64.whl",
    size: 22519308,
    sha256: "d52510bbbcc880c13b826f7d75cdf33ac5cf0bb864d960000fc29ce73f0cb83e",
    entry: "onnxruntime/capi/libonnxruntime.1.32.0.dylib",
    file_name: "libonnxruntime.1.32.0.dylib",
    file_sha256: "fa585fabbea65b823b9a8f7e27d46aee3989d1be7e36b528203d3a1fd613aae7",
    file_size: 35272344,
};
const MACOS_AARCH64_GPU: NativeAsset = NativeAsset {
    url: "https://files.pythonhosted.org/packages/b7/36/87398c782af00f7f49efbff0b2e17f650b22788939e9b440a3e576ff73db/onnxruntime_ep_webgpu-0.6.0-py3-none-macosx_14_0_universal2.whl",
    size: 5069045,
    sha256: "a4cb7f57f74dcebf6b420413dbc6c7624fa8153ff546dbff2a21109935274cc5",
    entry: "onnxruntime_ep_webgpu/libonnxruntime_providers_webgpu.dylib",
    file_name: "libonnxruntime_providers_webgpu.dylib",
    file_sha256: "5a52ebaa356ccee1e3ce115793466839571ea906b4b37cbc68aef579f4464792",
    file_size: 15024432,
};
pub(crate) fn platform_assets() -> Option<(&'static NativeAsset, &'static NativeAsset)> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Some((&LINUX_X86_64_CORE, &LINUX_X86_64_GPU));
    }
    if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        return Some((&LINUX_AARCH64_CORE, &LINUX_AARCH64_GPU));
    }
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        return Some((&WINDOWS_X86_64_CORE, &WINDOWS_X86_64_GPU));
    }
    if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        return Some((&WINDOWS_AARCH64_CORE, &WINDOWS_AARCH64_GPU));
    }
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Some((&MACOS_AARCH64_CORE, &MACOS_AARCH64_GPU));
    }
    None
}
