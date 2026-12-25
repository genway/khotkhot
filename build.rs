//! Lists the sounds to embed, and embeds the icons and manifest. The Rust GNU toolchain has no resource compiler,
//! so this writes the `.rsrc` section of an object file directly.

use std::{env, fs, path::Path};

const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
<dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
</windowsSettings></application>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
<supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
</assembly>"#;

const ICON: u32 = 3;
const ICON_GROUP: u32 = 14;
const MANIFEST_TYPE: u32 = 24;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    list_sounds();
    // Only Windows keeps icons inside the program.
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let mut icons = Vec::new();
    let mut groups = Vec::new();
    for (group, file) in [(1, "khotkhot.ico"), (2, "khotkhot-off.ico")] {
        println!("cargo:rerun-if-changed={file}");
        let ico = fs::read(file).unwrap();
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        let mut directory = ico[..6].to_vec();
        for entry in ico[6..6 + count * 16].chunks(16) {
            let long = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap()) as usize;
            let id = icons.len() as u32 + 1;
            icons.push((id, ico[long(12)..long(12) + long(8)].to_vec()));
            directory.extend(&entry[..12]);
            directory.extend((id as u16).to_le_bytes());
        }
        groups.push((group, directory));
    }
    let types = [(ICON, icons), (ICON_GROUP, groups), (MANIFEST_TYPE, vec![(1, MANIFEST.into())])];

    let object = Path::new(&env::var("OUT_DIR").unwrap()).join("resources.o");
    fs::write(&object, coff(&types)).unwrap();
    println!("cargo:rustc-link-arg-bins={}", object.display());
}

/// Types of the recordings in `packs`. Those in `sounds` name their own.
const PACKS: [(&str, &str); 6] = [
    ("Clicky", "alps-skcm-blue cherry-mx-blue-abs cherry-mx-blue-pbt ibm-buckling-spring kailh-box-navy"),
    ("Tactile", "cherry-mx-brown-abs cherry-mx-brown-pbt everglide-crystal-purple everglide-oreo"),
    ("Thocky", "drop-holy-panda gateron-ink-black"),
    ("Creamy", "durock-alpaca novelkeys-cream"),
    (
        "Smooth",
        "cherry-mx-black-abs cherry-mx-black-pbt cherry-mx-red-abs cherry-mx-red-pbt gateron-ink-red gateron-turquoise-tealios",
    ),
    ("Fun", "quirky-quack type-joy"),
];

/// Writes a Rust list of all sounds. With `KHOTKHOT_SOUNDS`, the address of a web folder, only the first sound is put
/// inside the app, and those in `sounds/private` are left out.
fn list_sounds() {
    println!("cargo:rerun-if-changed=sounds");
    println!("cargo:rerun-if-env-changed=KHOTKHOT_SOUNDS");
    let web = env::var("KHOTKHOT_SOUNDS").is_ok();
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("sounds");
    let mut list = Vec::new();
    for (kind, ids) in PACKS {
        for id in ids.split(' ') {
            list.push((root.join(format!("../packs/{id}.zip")), label(id), kind.to_owned()));
        }
    }
    let private = root.join("private");
    if !web && fs::read_dir(&private).is_ok_and(|mut files| files.any(|file| file.is_ok_and(|file| file.path().extension().is_some_and(|kind| kind == "zip")))) {
        // Such an app keeps its own sounds, so updates do not replace it.
        println!("cargo:rustc-env=KHOTKHOT_OWN=1");
    }
    let folders = [Some(root.clone()), (!web).then_some(private)];
    for entry in folders.into_iter().flatten().filter_map(|folder| fs::read_dir(folder).ok()).flatten() {
        let file = entry.unwrap().path();
        if file.extension().is_some_and(|kind| kind == "zip") {
            let mut zip = zip::ZipArchive::new(fs::File::open(&file).unwrap()).unwrap();
            let config: serde_json::Value = serde_json::from_reader(zip.by_name("config.json").unwrap()).unwrap();
            let text = |key: &str| config["metadata"][key].as_str().expect("name and type").to_owned();
            list.push((file, text("name"), text("type")));
        }
    }
    let line = |(file, name, kind): &(std::path::PathBuf, String, String)| {
        let (id, size) = (file.file_stem().unwrap().to_str().unwrap(), fs::metadata(file).unwrap().len());
        let bytes = if web && id != "cherry-mx-black-abs" { "None".into() } else { format!("Some(include_bytes!({file:?}))") };
        format!("({id:?}, {name:?}, {kind:?}, {size}, {bytes}),\n")
    };
    let list: String = list.iter().map(line).collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("sounds.rs"), format!("&[{list}]")).unwrap();
}

/// The name of a recording in `packs`, from its file name.
fn label(id: &str) -> String {
    let words = id.split('-').map(|word| match word {
        "ibm" | "skcm" | "mx" | "abs" | "pbt" => word.to_uppercase(),
        "novelkeys" => "NovelKeys".into(),
        _ => word[..1].to_uppercase() + &word[1..],
    });
    words.collect::<Vec<_>>().join(" ").replace("Type Joy", "Type Joy · WebDevCody")
}

type Resources = Vec<(u32, Vec<u8>)>;

fn coff(types: &[(u32, Resources)]) -> Vec<u8> {
    // The processor, and its name for an address that counts from the start of the program (ADDR32NB).
    let (machine, address) = if env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "aarch64" { (0xAA64, 2u16) } else { (0x8664, 3) };
    fn put(to: &mut Vec<u8>, values: &[u32]) {
        values.iter().for_each(|value| to.extend(value.to_le_bytes()));
    }
    // Directory levels: type, then id, then language. Every table is 16 bytes plus 8 per entry.
    let total: usize = types.iter().map(|(_, list)| list.len()).sum();
    let ids_at = 16 + 8 * types.len();
    let languages_at = ids_at + types.iter().map(|(_, list)| 16 + 8 * list.len()).sum::<usize>();
    let entries_at = languages_at + 24 * total;
    let data_at = entries_at + 16 * total;
    const SUBDIRECTORY: u32 = 1 << 31;
    const ENGLISH: u32 = 1033;

    let (mut root, mut ids, mut languages, mut entries) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut data, mut relocations) = (Vec::new(), Vec::new());
    put(&mut root, &[0, 0, 0, (types.len() as u32) << 16]);
    for (kind, list) in types {
        put(&mut root, &[*kind, (ids_at + ids.len()) as u32 | SUBDIRECTORY]);
        put(&mut ids, &[0, 0, 0, (list.len() as u32) << 16]);
        for (id, bytes) in list {
            put(&mut ids, &[*id, (languages_at + languages.len()) as u32 | SUBDIRECTORY]);
            put(&mut languages, &[0, 0, 0, 1 << 16, ENGLISH, (entries_at + entries.len()) as u32]);
            // The linker turns this offset into an address.
            put(&mut relocations, &[(entries_at + entries.len()) as u32, 0]);
            relocations.extend(address.to_le_bytes());
            put(&mut entries, &[(data_at + data.len()) as u32, bytes.len() as u32, 0, 0]);
            data.extend(bytes);
            data.resize(data.len().next_multiple_of(8), 0);
        }
    }
    let section = [root, ids, languages, entries, data].concat();

    let relocations_at = 60 + section.len() as u32;
    let symbols_at = relocations_at + relocations.len() as u32;
    let mut object = Vec::new();
    put(&mut object, &[machine | 1 << 16, 0, symbols_at, 1, 0]);
    object.extend(b".rsrc\0\0\0");
    put(&mut object, &[0, 0, section.len() as u32, 60, relocations_at, 0, total as u32, 0x4030_0040]);
    object.extend(section);
    object.extend(relocations);
    object.extend(b".rsrc\0\0\0");
    put(&mut object, &[0]);
    object.extend([1, 0, 0, 0, 3, 0]);
    put(&mut object, &[4]);
    object
}
