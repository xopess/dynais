use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use crate::config::share_dir;
use crate::APP_VERSION;

pub const CLOCK_FONTS: &[(&str, &str, &str)] = &[
    ("original", "", ""),
    ("inter", "Inter", "ofl/inter/Inter%5Bopsz%2Cwght%5D.ttf"),
    ("roboto", "Roboto", "ofl/roboto/Roboto%5Bwdth%2Cwght%5D.ttf"),
    ("poppins", "Poppins", "ofl/poppins/Poppins-SemiBold.ttf"),
    ("montserrat", "Montserrat", "ofl/montserrat/Montserrat%5Bwght%5D.ttf"),
    ("outfit", "Outfit", "ofl/outfit/Outfit%5Bwght%5D.ttf"),
    ("space_grotesk", "Space Grotesk", "ofl/spacegrotesk/SpaceGrotesk%5Bwght%5D.ttf"),
    ("plus_jakarta", "Plus Jakarta Sans", "ofl/plusjakartasans/PlusJakartaSans%5Bwght%5D.ttf"),
    ("sora", "Sora", "ofl/sora/Sora%5Bwght%5D.ttf"),
    ("urbanist", "Urbanist", "ofl/urbanist/Urbanist%5Bwght%5D.ttf"),
    ("manrope", "Manrope", "ofl/manrope/Manrope%5Bwght%5D.ttf"),
    ("dm_sans", "DM Sans", "ofl/dmsans/DMSans%5Bopsz%2Cwght%5D.ttf"),
    ("rubik", "Rubik", "ofl/rubik/Rubik%5Bwght%5D.ttf"),
    ("nunito", "Nunito", "ofl/nunito/Nunito%5Bwght%5D.ttf"),
    ("quicksand", "Quicksand", "ofl/quicksand/Quicksand%5Bwght%5D.ttf"),
    ("comfortaa", "Comfortaa", "ofl/comfortaa/Comfortaa%5Bwght%5D.ttf"),
    ("varela_round", "Varela Round", "ofl/varelaround/VarelaRound-Regular.ttf"),
    ("exo2", "Exo 2", "ofl/exo2/Exo2%5Bwght%5D.ttf"),
    ("orbitron", "Orbitron", "ofl/orbitron/Orbitron%5Bwght%5D.ttf"),
    ("oxanium", "Oxanium", "ofl/oxanium/Oxanium%5Bwght%5D.ttf"),
    ("chakra_petch", "Chakra Petch", "ofl/chakrapetch/ChakraPetch-SemiBold.ttf"),
    ("rajdhani", "Rajdhani", "ofl/rajdhani/Rajdhani-SemiBold.ttf"),
    ("teko", "Teko", "ofl/teko/Teko%5Bwght%5D.ttf"),
    ("audiowide", "Audiowide", "ofl/audiowide/Audiowide-Regular.ttf"),
    ("michroma", "Michroma", "ofl/michroma/Michroma-Regular.ttf"),
    ("syne", "Syne", "ofl/syne/Syne%5Bwght%5D.ttf"),
    ("righteous", "Righteous", "ofl/righteous/Righteous-Regular.ttf"),
    ("bebas_neue", "Bebas Neue", "ofl/bebasneue/BebasNeue-Regular.ttf"),
    ("anton", "Anton", "ofl/anton/Anton-Regular.ttf"),
    ("oswald", "Oswald", "ofl/oswald/Oswald%5Bwght%5D.ttf"),
    ("barlow", "Barlow", "ofl/barlow/Barlow-SemiBold.ttf"),
    ("kanit", "Kanit", "ofl/kanit/Kanit-SemiBold.ttf"),
    ("jetbrains_mono", "JetBrains Mono", "ofl/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf"),
    ("fira_code", "Fira Code", "ofl/firacode/FiraCode%5Bwght%5D.ttf"),
    ("space_mono", "Space Mono", "ofl/spacemono/SpaceMono-Bold.ttf"),
    ("ibm_plex_mono", "IBM Plex Mono", "ofl/ibmplexmono/IBMPlexMono-SemiBold.ttf"),
    ("share_tech_mono", "Share Tech Mono", "ofl/sharetechmono/ShareTechMono-Regular.ttf"),
    ("cinzel", "Cinzel", "ofl/cinzel/Cinzel%5Bwght%5D.ttf"),
    ("playfair", "Playfair Display", "ofl/playfairdisplay/PlayfairDisplay%5Bwght%5D.ttf"),
    ("lora", "Lora", "ofl/lora/Lora%5Bwght%5D.ttf"),
    ("zilla_slab", "Zilla Slab", "ofl/zillaslab/ZillaSlab-SemiBold.ttf"),
];

pub fn is_known_clock_font(font_id: &str) -> bool {
    CLOCK_FONTS.iter().any(|&(id, _, _)| id == font_id)
}

pub fn fonts_dir() -> PathBuf {
    share_dir().join("fonts")
}

pub fn ensure_clock_font_cached(font_id: &str, download_if_missing: bool) -> (String, String) {
    let fid = font_id.trim();
    if fid.is_empty() || fid == "original" {
        return (String::new(), String::new());
    }
    let Some(&(_, family, rel_path)) = CLOCK_FONTS.iter().find(|&&(id, _, _)| id == fid) else {
        return (String::new(), String::new());
    };
    let dir = fonts_dir();
    let _ = fs::create_dir_all(&dir);
    let ttf_path = dir.join(format!("{}.ttf", fid));

    if let Ok(meta) = fs::metadata(&ttf_path) {
        if meta.is_file() && meta.len() > 1024 {
            return (format!("file://{}", ttf_path.display()), family.to_string());
        }
    }

    if !download_if_missing || rel_path.is_empty() {
        return (String::new(), family.to_string());
    }

    let url = format!("https://raw.githubusercontent.com/google/fonts/main/{}", rel_path);
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .build();
    if let Ok(resp) = agent
        .get(&url)
        .set("User-Agent", &format!("DynaIS/{}", APP_VERSION))
        .call()
    {
        let mut buf = Vec::new();
        if resp
            .into_reader()
            .take(5 * 1024 * 1024)
            .read_to_end(&mut buf)
            .is_ok()
            && buf.len() > 1024
            && (&buf[..4] == b"\x00\x01\x00\x00" || &buf[..4] == b"OTTO" || &buf[..4] == b"true")
        {
            let tmp_path = dir.join(format!(".{}_{}.ttf", fid, std::process::id()));
            if fs::write(&tmp_path, &buf).is_ok() {
                let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o644));
                if fs::rename(&tmp_path, &ttf_path).is_ok() {
                    return (format!("file://{}", ttf_path.display()), family.to_string());
                }
                let _ = fs::remove_file(&tmp_path);
            }
        }
    }

    (String::new(), family.to_string())
}
