use std::env;
use std::fs;
use std::path::PathBuf;

const ICON_REL_PATH: &str = "assets/icons/app.ico";

fn align4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn patch_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

struct IcoFrame {
    width: u8,
    height: u8,
    color_count: u8,
    reserved: u8,
    planes: u16,
    bit_count: u16,
    data: Vec<u8>,
}

fn parse_ico(bytes: &[u8]) -> Vec<IcoFrame> {
    assert!(bytes.len() >= 6, "ICO file too short");
    let reserved = u16::from_le_bytes([bytes[0], bytes[1]]);
    let ico_type = u16::from_le_bytes([bytes[2], bytes[3]]);
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    assert!(reserved == 0 && ico_type == 1 && count > 0, "Invalid ICO header");
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let e = 6 + i * 16;
        assert!(e + 16 <= bytes.len(), "Truncated ICO directory entry");
        let size = u32::from_le_bytes([bytes[e + 8], bytes[e + 9], bytes[e + 10], bytes[e + 11]]) as usize;
        let off = u32::from_le_bytes([bytes[e + 12], bytes[e + 13], bytes[e + 14], bytes[e + 15]]) as usize;
        assert!(off + size <= bytes.len(), "Truncated ICO frame payload");
        frames.push(IcoFrame {
            width: bytes[e],
            height: bytes[e + 1],
            color_count: bytes[e + 2],
            reserved: bytes[e + 3],
            planes: u16::from_le_bytes([bytes[e + 4], bytes[e + 5]]),
            bit_count: u16::from_le_bytes([bytes[e + 6], bytes[e + 7]]),
            data: bytes[off..off + size].to_vec(),
        });
    }
    frames
}

fn write_res_dir_header(buf: &mut Vec<u8>, id_entries: u16) {
    push_u32(buf, 0); // Characteristics
    push_u32(buf, 0); // TimeDateStamp
    push_u16(buf, 0); // MajorVersion
    push_u16(buf, 0); // MinorVersion
    push_u16(buf, 0); // NumberOfNamedEntries
    push_u16(buf, id_entries);
}

fn build_rsrc_section(frames: &[IcoFrame]) -> (Vec<u8>, Vec<u32>) {
    let n = frames.len();
    let mut rsrc = Vec::new();
    let mut rva_relocs = Vec::new();

    // Level 1: root (2 entries: RT_ICON=3, RT_GROUP_ICON=14)
    let l1_off = 0usize;
    write_res_dir_header(&mut rsrc, 2);
    push_u32(&mut rsrc, 3);
    push_u32(&mut rsrc, 0); // patch -> l2_icon
    push_u32(&mut rsrc, 14);
    push_u32(&mut rsrc, 0); // patch -> l2_group

    // Level 2: RT_ICON (N entries: ID 1..=N)
    let l2_icon_off = rsrc.len();
    write_res_dir_header(&mut rsrc, n as u16);
    let mut l2_icon_patches = Vec::with_capacity(n);
    for i in 0..n {
        push_u32(&mut rsrc, (i + 1) as u32);
        l2_icon_patches.push(rsrc.len());
        push_u32(&mut rsrc, 0);
    }

    // Level 2: RT_GROUP_ICON (1 entry: ID 1)
    let l2_group_off = rsrc.len();
    write_res_dir_header(&mut rsrc, 1);
    push_u32(&mut rsrc, 1);
    let l2_group_patch = rsrc.len();
    push_u32(&mut rsrc, 0);

    // Level 3: LangID 0x0409 for each RT_ICON
    let mut l3_icon_offs = Vec::with_capacity(n);
    let mut l3_icon_patches = Vec::with_capacity(n);
    for _ in 0..n {
        l3_icon_offs.push(rsrc.len());
        write_res_dir_header(&mut rsrc, 1);
        push_u32(&mut rsrc, 0x0409);
        l3_icon_patches.push(rsrc.len());
        push_u32(&mut rsrc, 0);
    }

    // Level 3: LangID 0x0409 for RT_GROUP_ICON
    let l3_group_off = rsrc.len();
    write_res_dir_header(&mut rsrc, 1);
    push_u32(&mut rsrc, 0x0409);
    let l3_group_patch = rsrc.len();
    push_u32(&mut rsrc, 0);

    // IMAGE_RESOURCE_DATA_ENTRY for each icon + 1 group
    let mut de_icon_offs = Vec::with_capacity(n);
    let mut de_icon_data_patches = Vec::with_capacity(n);
    for f in frames {
        let off = rsrc.len();
        de_icon_offs.push(off);
        rva_relocs.push(off as u32);
        de_icon_data_patches.push(off);
        push_u32(&mut rsrc, 0); // DataRVA patched below
        push_u32(&mut rsrc, f.data.len() as u32);
        push_u32(&mut rsrc, 0); // CodePage
        push_u32(&mut rsrc, 0); // Reserved
    }

    let de_group_off = rsrc.len();
    let group_size = 6 + n * 14;
    rva_relocs.push(de_group_off as u32);
    push_u32(&mut rsrc, 0); // DataRVA patched below
    push_u32(&mut rsrc, group_size as u32);
    push_u32(&mut rsrc, 0);
    push_u32(&mut rsrc, 0);

    // Patch directory pointers
    patch_u32(&mut rsrc, l1_off + 16 + 4, 0x8000_0000 | (l2_icon_off as u32));
    patch_u32(&mut rsrc, l1_off + 16 + 12, 0x8000_0000 | (l2_group_off as u32));
    for i in 0..n {
        patch_u32(&mut rsrc, l2_icon_patches[i], 0x8000_0000 | (l3_icon_offs[i] as u32));
        patch_u32(&mut rsrc, l3_icon_patches[i], de_icon_offs[i] as u32);
    }
    patch_u32(&mut rsrc, l2_group_patch, 0x8000_0000 | (l3_group_off as u32));
    patch_u32(&mut rsrc, l3_group_patch, de_group_off as u32);

    // Append icon frame payloads (4-byte aligned)
    for (i, f) in frames.iter().enumerate() {
        align4(&mut rsrc);
        let data_off = rsrc.len() as u32;
        patch_u32(&mut rsrc, de_icon_data_patches[i], data_off);
        rsrc.extend_from_slice(&f.data);
    }

    // Append GRPICONDIR payload (4-byte aligned)
    align4(&mut rsrc);
    let grp_data_off = rsrc.len() as u32;
    patch_u32(&mut rsrc, de_group_off, grp_data_off);
    push_u16(&mut rsrc, 0); // idReserved
    push_u16(&mut rsrc, 1); // idType (RT_ICON)
    push_u16(&mut rsrc, n as u16);
    for (i, f) in frames.iter().enumerate() {
        rsrc.push(f.width);
        rsrc.push(f.height);
        rsrc.push(f.color_count);
        rsrc.push(f.reserved);
        push_u16(&mut rsrc, f.planes);
        push_u16(&mut rsrc, f.bit_count);
        push_u32(&mut rsrc, f.data.len() as u32);
        push_u16(&mut rsrc, (i + 1) as u16); // nID
    }
    align4(&mut rsrc);

    (rsrc, rva_relocs)
}

fn build_coff_object(rsrc: &[u8], relocs: &[u32], machine: u16, reloc_type: u16) -> Vec<u8> {
    let raw_ptr = 20u32 + 40u32;
    let reloc_ptr = raw_ptr + (rsrc.len() as u32);
    let sym_ptr = reloc_ptr + ((relocs.len() * 10) as u32);

    let mut obj = Vec::with_capacity((sym_ptr + 22) as usize);
    // IMAGE_FILE_HEADER (20 bytes)
    push_u16(&mut obj, machine);
    push_u16(&mut obj, 1); // NumberOfSections
    push_u32(&mut obj, 0); // TimeDateStamp
    push_u32(&mut obj, sym_ptr);
    push_u32(&mut obj, 1); // NumberOfSymbols
    push_u16(&mut obj, 0); // SizeOfOptionalHeader
    push_u16(&mut obj, 0); // Characteristics

    // IMAGE_SECTION_HEADER ".rsrc" (40 bytes)
    obj.extend_from_slice(b".rsrc\0\0\0");
    push_u32(&mut obj, 0); // VirtualSize
    push_u32(&mut obj, 0); // VirtualAddress
    push_u32(&mut obj, rsrc.len() as u32);
    push_u32(&mut obj, raw_ptr);
    push_u32(&mut obj, reloc_ptr);
    push_u32(&mut obj, 0); // PointerToLinenumbers
    push_u16(&mut obj, relocs.len() as u16);
    push_u16(&mut obj, 0); // NumberOfLinenumbers
    push_u32(&mut obj, 0x4030_0040); // CNT_INITIALIZED_DATA | ALIGN_4BYTES | MEM_READ

    // Section raw data
    obj.extend_from_slice(rsrc);

    // IMAGE_RELOCATION entries (10 bytes each)
    for &va in relocs {
        push_u32(&mut obj, va);
        push_u32(&mut obj, 0); // SymbolTableIndex = .rsrc section symbol
        push_u16(&mut obj, reloc_type);
    }

    // IMAGE_SYMBOL (18 bytes) for ".rsrc"
    obj.extend_from_slice(b".rsrc\0\0\0");
    push_u32(&mut obj, 0); // Value
    push_u16(&mut obj, 1); // SectionNumber (1-based)
    push_u16(&mut obj, 0); // Type
    obj.push(3); // IMAGE_SYM_CLASS_STATIC
    obj.push(0); // NumberOfAuxSymbols

    // Empty string table (4 bytes)
    push_u32(&mut obj, 4);
    obj
}

fn main() {
    println!("cargo:rerun-if-changed={ICON_REL_PATH}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let (machine, reloc_type) = match arch.as_str() {
        "x86_64" => (0x8664u16, 3u16),  // IMAGE_REL_AMD64_ADDR32NB
        "x86" => (0x014cu16, 7u16),     // IMAGE_REL_I386_DIR32NB
        "aarch64" => (0xaa64u16, 2u16), // IMAGE_REL_ARM64_ADDR32NB
        _ => return,
    };

    let ico_bytes = fs::read(ICON_REL_PATH).expect("Failed to read application icon");
    let frames = parse_ico(&ico_bytes);
    let (rsrc, relocs) = build_rsrc_section(&frames);
    let coff = build_coff_object(&rsrc, &relocs, machine, reloc_type);

    let out_path = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set")).join("app_icon.o");
    fs::write(&out_path, coff).expect("Failed to write app_icon.o");
    println!("cargo:rustc-link-arg-bins={}", out_path.display());
}
