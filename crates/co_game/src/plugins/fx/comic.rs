//! FX6 (wave 5b) — E1 era lettering library + comic overlays (E1 focus/speed lines, screen-tones, panel border,
//! entrance cut-in) + E2 impact frames (2-4 rendered frames of inverted ink / colour flash) and the hit-stop.
//!
//! Eras follow the comic's history of the page (PROMPT E1): 1954-65 franco-belgian ligne claire (clean rounded
//! lettering, French SFX), 1966-85 American pulp (Bangers, big yellow/red caps), 1986-2000 manga (brush marker,
//! romanised katakana SFX, black letters with a white contour), 2001+ graphic novel (typewriter, sparse lowercase).
//! Every word, font and word style the FX lane letters goes through `era_word`/`era_shot_word`/`era_style`.
//!
//! Kill switches: `CO_FX6_OFF=1` (all wave-5 FX: era words fall back to the wave-4 words, no overlays, no impact
//! frames, no hit-stop), `CO_FX6_IMPACT_OFF=1` (impact frames + hit-stop), `CO_FX6_HITSTOP_OFF=1` (hit-stop only),
//! `CO_FX6_BORDER_OFF=1` (panel border). The settings' "comic panels" switch also turns impact frames off.
use super::{ImpactKind as PKind, WClass};
use crate::state::*;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use co_core::brush::{self, Beat, BlowLaw};

pub fn env_on(k: &str) -> bool {
    std::env::var(k).is_ok_and(|v| v == "1")
}

/// FX6 master kill switch.
pub fn fx6_off() -> bool {
    env_on("CO_FX6_OFF")
}

// ---------------------------------------------------------------- E1: eras

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Era {
    /// 1954-1965: Hergé / Franco-Belgian ligne claire.
    #[default]
    LigneClaire,
    /// 1966-1985: American pulp / bronze-age comics.
    Pulp,
    /// 1986-2000: manga (romanised katakana SFX).
    Manga,
    /// 2001+: graphic novel (Miller / Mignola noir).
    GraphicNovel,
}

impl Era {
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL: [Era; 4] = [Era::LigneClaire, Era::Pulp, Era::Manga, Era::GraphicNovel];
    pub fn index(self) -> usize {
        self as usize
    }
}

pub fn era_for_year(year: u32) -> Era {
    match year {
        0..=1965 => Era::LigneClaire,
        1966..=1985 => Era::Pulp,
        1986..=2000 => Era::Manga,
        _ => Era::GraphicNovel,
    }
}

/// Lettering font of an era (all OFL, `assets/fonts/`).
pub fn era_font(era: Era) -> &'static str {
    match era {
        Era::LigneClaire => "fonts/ComicNeue-Bold.ttf",
        Era::Pulp => "fonts/Bangers-Regular.ttf",
        Era::Manga => "fonts/PermanentMarker-Regular.ttf",
        Era::GraphicNovel => "fonts/SpecialElite-Regular.ttf",
    }
}

/// How an era letters a word: size multiplier, tilt multiplier, and `invert` = neutral (paper) words are printed
/// black with a paper contour (manga), `mute` = fills drained toward grey (graphic novel).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EraStyle {
    pub size: f32,
    pub tilt: f32,
    pub invert: bool,
    pub mute: f32,
}

pub fn era_style(era: Era) -> EraStyle {
    match era {
        Era::LigneClaire => EraStyle { size: 0.95, tilt: 0.45, invert: false, mute: 0.0 },
        Era::Pulp => EraStyle { size: 1.12, tilt: 1.25, invert: false, mute: 0.0 },
        Era::Manga => EraStyle { size: 1.15, tilt: 1.5, invert: true, mute: 0.0 },
        Era::GraphicNovel => EraStyle { size: 0.9, tilt: 0.3, invert: false, mute: 0.55 },
    }
}

/// Every lettered event besides gunshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Impact(PKind),
    Ricochet,
    Explosion,
    Kick,
    GlassBreak,
    GlassCrunch,
    Fire,
    /// A robot plate / limb torn off.
    RobotPart,
    /// Over-heated barrel.
    Hiss,
    Landing,
    Footstep,
    Door,
    Smoke,
    /// The player's confirmed body hit.
    BodyHit,
    /// The player is hit.
    Hurt,
    Destroyed,
    Entrance(co_world::EntranceKind),
    /// Boss menace (manga GOGOGO).
    Menace,
    /// Launcher / mortar thump.
    Launcher,
    /// A magazine hits the floor (MOTION6 cue).
    MagDrop,
    /// Boss wind-up telegraph (TACTICS4 `boss_windup01`).
    Windup,
}

/// Number of `Sfx` variants with distinct words (tests sweep them).
#[cfg_attr(not(test), allow(dead_code))]
pub const SFX_SAMPLES: usize = 24;

#[cfg_attr(not(test), allow(dead_code))]
pub fn all_sfx() -> [Sfx; SFX_SAMPLES] {
    use co_world::EntranceKind as E;
    [
        Sfx::Impact(PKind::Splinters),
        Sfx::Impact(PKind::Sparks),
        Sfx::Impact(PKind::Shards),
        Sfx::Impact(PKind::Dust),
        Sfx::Impact(PKind::Splash),
        Sfx::Impact(PKind::Soft),
        Sfx::Ricochet,
        Sfx::Explosion,
        Sfx::Kick,
        Sfx::GlassBreak,
        Sfx::GlassCrunch,
        Sfx::Fire,
        Sfx::RobotPart,
        Sfx::Hiss,
        Sfx::Landing,
        Sfx::Footstep,
        Sfx::Door,
        Sfx::Smoke,
        Sfx::BodyHit,
        Sfx::Hurt,
        Sfx::Destroyed,
        Sfx::Entrance(E::Rappel),
        Sfx::Entrance(E::DoorBreach),
        Sfx::Menace,
    ]
}

/// Onomatopoeia of `ev` in `era`. `seed` picks among an entry's variants (so repeated events vary).
pub fn era_word(era: Era, ev: Sfx, seed: u32) -> &'static str {
    use co_world::EntranceKind as E;
    use Era::*;
    let v: &[&'static str] = match (era, ev) {
        // ---- ligne claire (French BD lettering)
        (LigneClaire, Sfx::Impact(PKind::Splinters)) => &["TOC!", "CRAC!"],
        (LigneClaire, Sfx::Impact(PKind::Sparks)) => &["BONG!", "DING!"],
        (LigneClaire, Sfx::Impact(PKind::Shards)) => &["CRAC!", "CLING!"],
        (LigneClaire, Sfx::Impact(PKind::Dust)) => &["TCHAK", "POC!"],
        (LigneClaire, Sfx::Impact(PKind::Splash)) => &["PLOUF!", "FLOC!"],
        (LigneClaire, Sfx::Impact(PKind::Soft)) => &["POC", "FLOP"],
        (LigneClaire, Sfx::Ricochet) => &["PIOU!", "TCHIOU!"],
        (LigneClaire, Sfx::Explosion) => &["BADABOUM!", "BOUM!"],
        (LigneClaire, Sfx::Kick) => &["PAF!", "VLAN!"],
        (LigneClaire, Sfx::GlassBreak) => &["KRRRSH!", "CRAC!"],
        (LigneClaire, Sfx::GlassCrunch) => &["crr...", "cric"],
        (LigneClaire, Sfx::Fire) => &["WHOUF!", "CRAC CRAC"],
        (LigneClaire, Sfx::RobotPart) => &["BLONG!", "CLANG!"],
        (LigneClaire, Sfx::Hiss) => &["PSSSHH", "FSSS"],
        (LigneClaire, Sfx::Landing) => &["BOUM", "POUF"],
        (LigneClaire, Sfx::Footstep) => &["tap tap", "toc toc"],
        (LigneClaire, Sfx::Door) => &["CLAC", "GRIII"],
        (LigneClaire, Sfx::Smoke) => &["POUF!", "FUMP!"],
        (LigneClaire, Sfx::BodyHit) => &["VLAN!", "PAF!"],
        (LigneClaire, Sfx::Hurt) => &["AIE!", "OUF!"],
        (LigneClaire, Sfx::Destroyed) => &["CRAAAC!", "PATATRAS!"],
        (LigneClaire, Sfx::Entrance(E::Rappel)) => &["ZIIIP!"],
        (LigneClaire, Sfx::Entrance(E::DoorBreach)) => &["BLAM!"],
        (LigneClaire, Sfx::Entrance(E::Van)) => &["VROUM!"],
        (LigneClaire, Sfx::Entrance(E::Lift)) => &["DING!"],
        (LigneClaire, Sfx::Entrance(E::Parachute)) => &["FLOP!"],
        (LigneClaire, Sfx::Menace) => &["GRRR..."],
        (LigneClaire, Sfx::Launcher) => &["TONK!"],
        (LigneClaire, Sfx::MagDrop) => &["CLAC", "TOC"],
        (LigneClaire, Sfx::Windup) => &["VRRRR..."],
        // ---- pulp (American 70s caps)
        (Pulp, Sfx::Impact(PKind::Splinters)) => &["THUNK!", "TOK!"],
        (Pulp, Sfx::Impact(PKind::Sparks)) => &["KLANG!", "SPANG!"],
        (Pulp, Sfx::Impact(PKind::Shards)) => &["KRASH!", "KRSSH!"],
        (Pulp, Sfx::Impact(PKind::Dust)) => &["CHAK!", "TCHAK!"],
        (Pulp, Sfx::Impact(PKind::Splash)) => &["SPLOOSH!", "SPLASH!"],
        (Pulp, Sfx::Impact(PKind::Soft)) => &["THUP", "PFUT"],
        (Pulp, Sfx::Ricochet) => &["PTWANG!", "PIOUU!"],
        (Pulp, Sfx::Explosion) => &["KA-BOOOM!", "BLAMMM!"],
        (Pulp, Sfx::Kick) => &["POW!", "WHAM!", "BIFF!"],
        (Pulp, Sfx::GlassBreak) => &["KRASSSH!", "SMASH!"],
        (Pulp, Sfx::GlassCrunch) => &["krnch", "krik"],
        (Pulp, Sfx::Fire) => &["FWOOOSH!", "WHOOMPH!"],
        (Pulp, Sfx::RobotPart) => &["SKRANNK!", "KRUNNCH!"],
        (Pulp, Sfx::Hiss) => &["SSSSSS", "TSSSS!"],
        (Pulp, Sfx::Landing) => &["THUD!", "WHUMP!"],
        (Pulp, Sfx::Footstep) => &["TAP TAP", "TMP TMP"],
        (Pulp, Sfx::Door) => &["KLAK", "SKREEK"],
        (Pulp, Sfx::Smoke) => &["FUMP!", "WHUFF!"],
        (Pulp, Sfx::BodyHit) => &["WHAK!", "THWAK!"],
        (Pulp, Sfx::Hurt) => &["UNH!", "OOF!"],
        (Pulp, Sfx::Destroyed) => &["KRAKK!", "KRUNCH!"],
        (Pulp, Sfx::Entrance(E::Rappel)) => &["ZZZWIP!"],
        (Pulp, Sfx::Entrance(E::DoorBreach)) => &["KRUNCH!"],
        (Pulp, Sfx::Entrance(E::Van)) => &["SKREEECH!"],
        (Pulp, Sfx::Entrance(E::Lift)) => &["PING!"],
        (Pulp, Sfx::Entrance(E::Parachute)) => &["FWUMP!"],
        (Pulp, Sfx::Menace) => &["RUMBLE..."],
        (Pulp, Sfx::Launcher) => &["THOOMP!"],
        (Pulp, Sfx::MagDrop) => &["KLAK!", "KLUNK"],
        (Pulp, Sfx::Windup) => &["WHIRRRR!"],
        // ---- manga (romanised katakana SFX)
        (Manga, Sfx::Impact(PKind::Splinters)) => &["BAKI!", "MEKI!"],
        (Manga, Sfx::Impact(PKind::Sparks)) => &["GAKIN!", "KIN!"],
        (Manga, Sfx::Impact(PKind::Shards)) => &["PARIN!", "PARI!"],
        (Manga, Sfx::Impact(PKind::Dust)) => &["DOSU!", "BOSU!"],
        (Manga, Sfx::Impact(PKind::Splash)) => &["BASHA!", "ZAPPAN!"],
        (Manga, Sfx::Impact(PKind::Soft)) => &["BUSU", "ZUBO"],
        (Manga, Sfx::Ricochet) => &["CHUIN!", "KYUIN!"],
        (Manga, Sfx::Explosion) => &["DOGOOON!!", "ZUDOOM!!"],
        (Manga, Sfx::Kick) => &["DOKA!", "BAKI!", "GOSU!"],
        (Manga, Sfx::GlassBreak) => &["GASHAAN!", "PARIIN!"],
        (Manga, Sfx::GlassCrunch) => &["jari...", "jari jari"],
        (Manga, Sfx::Fire) => &["GOOOO", "BOOO!"],
        (Manga, Sfx::RobotPart) => &["GIGIGI!", "BACHI!"],
        (Manga, Sfx::Hiss) => &["SHUUU", "JUUU"],
        (Manga, Sfx::Landing) => &["DOSUN", "ZUN!"],
        (Manga, Sfx::Footstep) => &["ZA ZA", "TATA"],
        (Manga, Sfx::Door) => &["GACHA", "BATAN!"],
        (Manga, Sfx::Smoke) => &["BOWA!", "MOKU MOKU"],
        (Manga, Sfx::BodyHit) => &["DOSU!", "BISHI!"],
        (Manga, Sfx::Hurt) => &["GUH!", "UGH!"],
        (Manga, Sfx::Destroyed) => &["BAKOOM!", "GARAGARA"],
        (Manga, Sfx::Entrance(E::Rappel)) => &["SHUTTA!"],
        (Manga, Sfx::Entrance(E::DoorBreach)) => &["DOGAN!"],
        (Manga, Sfx::Entrance(E::Van)) => &["KIKIII!"],
        (Manga, Sfx::Entrance(E::Lift)) => &["PIN-PON"],
        (Manga, Sfx::Entrance(E::Parachute)) => &["BASA!"],
        (Manga, Sfx::Menace) => &["GOGOGOGO"],
        (Manga, Sfx::Launcher) => &["PON!"],
        (Manga, Sfx::MagDrop) => &["KASHAN", "GASHA"],
        (Manga, Sfx::Windup) => &["KIIIIN!!"],
        // ---- graphic novel (noir, sparse, lowercase)
        (GraphicNovel, Sfx::Impact(PKind::Splinters)) => &["tok", "krk"],
        (GraphicNovel, Sfx::Impact(PKind::Sparks)) => &["tink", "tang"],
        (GraphicNovel, Sfx::Impact(PKind::Shards)) => &["krsh", "tssk"],
        (GraphicNovel, Sfx::Impact(PKind::Dust)) => &["chk", "tchk"],
        (GraphicNovel, Sfx::Impact(PKind::Splash)) => &["splsh", "plsh"],
        (GraphicNovel, Sfx::Impact(PKind::Soft)) => &["thp", "fft"],
        (GraphicNovel, Sfx::Ricochet) => &["pt-wing", "zing"],
        (GraphicNovel, Sfx::Explosion) => &["BOOM.", "WHUMM."],
        (GraphicNovel, Sfx::Kick) => &["thud.", "krak."],
        (GraphicNovel, Sfx::GlassBreak) => &["KSSHH", "krssh"],
        (GraphicNovel, Sfx::GlassCrunch) => &["crnch", "krk"],
        (GraphicNovel, Sfx::Fire) => &["fwoom", "hsss"],
        (GraphicNovel, Sfx::RobotPart) => &["SKREEE", "kchnk"],
        (GraphicNovel, Sfx::Hiss) => &["hsss", "tssss"],
        (GraphicNovel, Sfx::Landing) => &["thump", "dmp"],
        (GraphicNovel, Sfx::Footstep) => &["tp tp", "tk tk"],
        (GraphicNovel, Sfx::Door) => &["klik", "kchk"],
        (GraphicNovel, Sfx::Smoke) => &["fmp", "hsss"],
        (GraphicNovel, Sfx::BodyHit) => &["thwak", "tchk"],
        (GraphicNovel, Sfx::Hurt) => &["nngh", "hk"],
        (GraphicNovel, Sfx::Destroyed) => &["krrk", "KRAK."],
        (GraphicNovel, Sfx::Entrance(E::Rappel)) => &["zzzip"],
        (GraphicNovel, Sfx::Entrance(E::DoorBreach)) => &["BANG."],
        (GraphicNovel, Sfx::Entrance(E::Van)) => &["skrrt"],
        (GraphicNovel, Sfx::Entrance(E::Lift)) => &["ding"],
        (GraphicNovel, Sfx::Entrance(E::Parachute)) => &["fwump"],
        (GraphicNovel, Sfx::Menace) => &["...whirr..."],
        (GraphicNovel, Sfx::Launcher) => &["tunk"],
        (GraphicNovel, Sfx::MagDrop) => &["clk", "tak"],
        (GraphicNovel, Sfx::Windup) => &["whrrrr"],
    };
    v[(seed as usize) % v.len()]
}

/// Gunshot onomatopoeia by era and weapon class (`burst` = this shooter fired < 0.35 s ago).
pub fn era_shot_word(era: Era, class: WClass, suppressed: bool, burst: bool) -> &'static str {
    use Era::*;
    use WClass::*;
    if suppressed {
        return match era {
            LigneClaire => "pfft",
            Pulp => "PFFT",
            Manga => "PSHU",
            GraphicNovel => "pft",
        };
    }
    match (era, class, burst) {
        (LigneClaire, Pistol, false) => "PAN!",
        (LigneClaire, Pistol, true) => "PAN! PAN!",
        (LigneClaire, Revolver, _) => "BANG!",
        (LigneClaire, Smg, false) => "TAC!",
        (LigneClaire, Smg, true) => "RA-TA-TA!",
        (LigneClaire, Rifle, false) => "PANG!",
        (LigneClaire, Rifle, true) => "RATATAT!",
        (LigneClaire, Sniper, _) => "KA-BANG!",
        (LigneClaire, Shotgun, _) => "BOUM!",
        (LigneClaire, Crossbow, _) => "ZIP!",
        (Pulp, Pistol, false) => "BLAM!",
        (Pulp, Pistol, true) => "BLAM! BLAM!",
        (Pulp, Revolver, _) => "KA-POW!",
        (Pulp, Smg, false) => "BUDDA!",
        (Pulp, Smg, true) => "BUDDA-BUDDA!",
        (Pulp, Rifle, false) => "KRAK!",
        (Pulp, Rifle, true) => "TAC-TAC-TAC!",
        (Pulp, Sniper, _) => "KA-BLAM!",
        (Pulp, Shotgun, _) => "BOOM!",
        (Pulp, Crossbow, _) => "THWIP!",
        (Manga, Pistol, false) => "BAKYUN!",
        (Manga, Pistol, true) => "BAKYUN BAKYUN!",
        (Manga, Revolver, _) => "DOKYUN!",
        (Manga, Smg, false) => "DADA!",
        (Manga, Smg, true) => "DORURURU!",
        (Manga, Rifle, false) => "ZUDON!",
        (Manga, Rifle, true) => "ZUGAGAGA!",
        (Manga, Sniper, _) => "ZUDOOON!",
        (Manga, Shotgun, _) => "DOGOOM!",
        (Manga, Crossbow, _) => "HYUN!",
        (GraphicNovel, Pistol, false) => "blam",
        (GraphicNovel, Pistol, true) => "blam blam",
        (GraphicNovel, Revolver, _) => "BLAM.",
        (GraphicNovel, Smg, false) => "brrt",
        (GraphicNovel, Smg, true) => "brrrrrt",
        (GraphicNovel, Rifle, false) => "krak",
        (GraphicNovel, Rifle, true) => "rak-rak-rak",
        (GraphicNovel, Sniper, _) => "KRAKOOM",
        (GraphicNovel, Shotgun, _) => "BOOM.",
        (GraphicNovel, Crossbow, _) => "thwip",
    }
}

/// Apply an era's lettering style to a word's colours: manga prints neutral (paper) fills black with a paper
/// contour, the graphic novel drains saturated fills toward its grey page. Returns (fill, contour).
pub fn era_colors(era: Era, fill: Color, contour: Color) -> (Color, Color) {
    let st = era_style(era);
    let s = fill.to_srgba();
    let (mx, mn) = (s.red.max(s.green).max(s.blue), s.red.min(s.green).min(s.blue));
    let neutral_bright = mx - mn < 0.16 && mn > 0.6;
    if st.invert && neutral_bright {
        return (contour, fill);
    }
    if st.mute > 0.0 {
        let g = 0.2126 * s.red + 0.7152 * s.green + 0.0722 * s.blue;
        let m = |c: f32| c + (g - c) * st.mute;
        return (Color::srgba(m(s.red), m(s.green), m(s.blue), s.alpha), contour);
    }
    (fill, contour)
}

/// Cut-in caption per entrance kind (TACTICS4's `co_ai::entrance::Kind::caption` wording).
pub fn entrance_caption(k: co_world::EntranceKind) -> &'static str {
    use co_world::EntranceKind as E;
    match k {
        E::Rappel => "FROM THE ROOF!",
        E::DoorBreach => "DOOR KICKED IN!",
        E::Van => "THE VAN!",
        E::Lift => "THE LIFT!",
        E::Parachute => "PARATROOPERS!",
    }
}

/// Seconds an entrance cut-in panel stays up.
pub const CUTIN_S: f32 = 1.6;

// ---------------------------------------------------------------- E2: impact frames + hit-stop (pure)

/// Pictures of an impact frame (2-4 by strength): negative, paper flash, tint, lines.
pub fn impact_frames(strength: f32) -> u8 {
    2 + (strength.clamp(0.0, 1.0) * 2.0).round() as u8
}

/// Each picture stands this long, real milliseconds, whatever the frame rate: 44 to 88 ms in all, as the hit-stop.
pub const IMPACT_PICTURE_MS: f32 = 22.0;

/// Which picture a rendered frame of length `dt_ms` shows, `ms` after the start: the one due in the middle of that frame, so a slow
/// machine ends at the nearest frame instead of always one too late.
pub fn impact_picture_in(ms: f32, dt_ms: f32, n: u8, hold: u8) -> Option<u8> {
    impact_picture(if ms <= 0.0 { 0.0 } else { ms + 0.5 * dt_ms }, n, hold)
}

/// Picture shown `ms` after the start (None = over). The first rendered frame has `ms` = 0, so the negative is always seen.
pub fn impact_picture(ms: f32, n: u8, hold: u8) -> Option<u8> {
    let k = (ms.max(0.0) / (IMPACT_PICTURE_MS * hold.max(1) as f32)) as u32;
    (k < n as u32).then_some(k as u8)
}

/// Hit-stop length, REAL seconds (40-90 ms by strength).
pub fn hitstop_s(strength: f32) -> f32 {
    0.04 + 0.05 * strength.clamp(0.0, 1.0)
}

/// Virtual-time speed during a hit-stop.
pub const HITSTOP_SPEED: f32 = 0.05;
/// Minimum real seconds between two impact frames / two hit-stops.
pub const IMPACT_COOLDOWN_S: f32 = 0.35;
pub const HITSTOP_COOLDOWN_S: f32 = 0.5;

/// What the overlay draws on impact frame `k` (0-based) of `n`: (panel fill rgba, line colour is paper?).
/// Frame 0 = inverted ink (dark panel, paper focus lines), 1 = paper flash with ink lines, 2 = era tint, 3 = lines only.
pub fn impact_look(k: u8, n: u8, kind: ImpactKind, ink: Color, paper: Color) -> (Color, bool) {
    let tint = match kind {
        ImpactKind::Headshot => Color::srgb(0.85, 0.12, 0.08),
        ImpactKind::Explosion => Color::srgb(1.0, 0.78, 0.15),
        ImpactKind::Kick | ImpactKind::BigHit => paper,
        ImpactKind::RobotPart => Color::srgb(0.35, 0.85, 1.0),
    };
    match (k, n) {
        (0, _) => (ink.with_alpha(0.78), true),
        (1, _) => (paper.with_alpha(0.55), false),
        (2, _) => (tint.with_alpha(0.32), false),
        _ => (Color::NONE, false),
    }
}

/// Focus line `i` of `n` converging on `c` (screen px), clear of a central disc `r0`: (centre, angle, length,
/// thickness). `j` 0..1 = per-line jitter (hand-drawn spacing).
pub fn focus_line(i: usize, n: usize, c: Vec2, scr: Vec2, r0: f32, j: f32) -> (Vec2, f32, f32, f32) {
    let a = (i as f32 + 0.5 + (j - 0.5) * 0.7) / n as f32 * std::f32::consts::TAU;
    let d = Vec2::new(a.cos(), a.sin());
    // Out to the farthest screen corner from c along d (lines run off the page).
    let far = scr.length();
    let inner = r0 * (0.85 + 0.5 * j);
    let len = (far - inner).max(10.0);
    let mid = c + d * (inner + len * 0.5);
    (mid, d.y.atan2(d.x), len, (scr.y * (0.006 + 0.012 * j)).max(2.0))
}

// ---------------------------------------------------------------- ECS: overlay

/// A blow on the page (wave 8, P3). Law: `co_core::brush`: anticipation (lines gather at the rim), contact (one or two pictures in
/// negative, lines run to the contact and leave it free), follow-through. `CO_W8_OFF=P3` = the wave-5 impact frames.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub kind: ImpactKind,
    pub strength: f32,
    /// Real ms since the contact.
    pub ms: f32,
    /// The flash limiter allowed the negative.
    pub flash: bool,
    pub pos: Option<Vec3>,
}

/// Impulse a kind of blow stands for, N s.
pub fn impulse_of(kind: ImpactKind, strength: f32) -> f32 {
    let full = match kind {
        ImpactKind::Kick => 120.0,
        ImpactKind::Headshot => 60.0,
        ImpactKind::BigHit => 90.0,
        ImpactKind::RobotPart => 160.0,
        ImpactKind::Explosion => 250.0,
    };
    full * strength.clamp(0.0, 1.0)
}

/// Focus line `i` of a blow at `c` (px): (centre, angle, length, thickness). It starts off the page and ends at the tip `brush::focus`
/// gives, so the contact stays free.
pub fn blow_line(i: usize, c: Vec2, scr: Vec2, j: f32, u: f32, law: &BlowLaw) -> (Vec2, f32, f32, f32) {
    let (d, r) = brush::focus(i, N_FOCUS, j, u, law);
    let inner = r * scr.y;
    let len = (scr.length() - inner).max(10.0);
    (c + d * (inner + len * 0.5), d.y.atan2(d.x), len, (scr.y * (0.006 + 0.012 * j) * (0.35 + 0.65 * u)).max(1.5))
}

/// FX6 overlay state (one writer: FX6). `impact` = active impact frame (kind, strength, ms since its first picture, pictures n, world point).
#[derive(Resource, Default)]
pub struct ComicFx {
    pub era: Era,
    pub off: bool,
    pub impact_off: bool,
    pub hitstop_off: bool,
    pub border_off: bool,
    /// QA: multiply the time of each picture (review captures only; 1 = default).
    pub hold: u8,
    pub impact: Option<(ImpactKind, f32, f32, u8, Option<Vec3>)>,
    pub blow: Option<Blow>,
    pub blow_law: BlowLaw,
    /// 0..1 how far lines have gathered before a kick lands, and where it will land.
    pub gather: f32,
    pub gather_at: Option<Vec3>,
    /// 1 at the contact .. 0: the panel breathes out.
    pub breath: f32,
    /// Real length of the last impact frame on screen, ms.
    pub impact_ms_last: f32,
    pub last_impact_real: f32,
    pub last_hitstop_real: f32,
    /// Real seconds left of the running hit-stop, and the speed to restore.
    pub hitstop_left: f32,
    pub hitstop_restore: f32,
    pub hitstop_active: bool,
    /// Whip-pan speed lines 0..1 (camera yaw rate).
    pub whip: f32,
    pub last_yaw: Option<f32>,
    /// Entrance cut-in: (word, screen-anchored world pos, real age).
    pub cutin: Option<(&'static str, Vec3, f32)>,
    pub cutin_caption: &'static str,
    /// Combat screen-tone 0..1 (suppression / alarm).
    pub tone: f32,
    /// Render host channel (Telemetry `fx_post_*`, read by render.rs once messages-FX6 R1 lands): ink inversion 0..1,
    /// impact point (uv), heat shimmer 0..1.
    pub post_invert: f32,
    pub post_c: Vec2,
    pub post_shimmer: f32,
    /// QA: `CO_FX6_TEST_TONE=<0..1>` forces the combat screen-tone (display only).
    pub test_tone: f32,
    /// The ink pass inverts the page on impact frames (render.rs host R1 landed): `CO_FX6_TRUE_INVERT=1` until it is default.
    pub true_invert: bool,
    // ---- counters (telemetry fx_*)
    pub impact_frames: u64,
    pub impact_by_kind: [u64; 5],
    pub impact_drawn: u64,
    pub hitstops: u64,
    pub hitstop_ms_total: f64,
    pub hitstop_ms_last: f32,
    pub focus_frames: u64,
    pub whip_frames: u64,
    pub cutins: u64,
    pub era_words: u64,
}

pub fn impact_kind_index(k: ImpactKind) -> usize {
    match k {
        ImpactKind::Headshot => 0,
        ImpactKind::BigHit => 1,
        ImpactKind::Explosion => 2,
        ImpactKind::Kick => 3,
        ImpactKind::RobotPart => 4,
    }
}

pub const N_FOCUS: usize = 44;
pub const N_WHIP: usize = 16;

#[derive(Component)]
pub struct ComicPanelFill;
#[derive(Component)]
pub struct ComicFocus(pub usize);
#[derive(Component)]
pub struct ComicWhip(pub usize);
#[derive(Component)]
pub struct ComicTone(pub usize);
#[derive(Component)]
pub struct ComicBorder(pub usize);
#[derive(Component)]
pub struct ComicCutin;
#[derive(Component)]
pub struct ComicCutinText;

/// Wedge sprite: sharp tip at the left (x = 0), full height at the right; white, tinted by `ImageNode.color`.
pub fn wedge_rgba(w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let half = (x as f32 + 0.5) / w as f32 * (h as f32 * 0.5);
            let dy = (y as f32 + 0.5 - h as f32 * 0.5).abs();
            let a = (half - dy + 0.5).clamp(0.0, 1.0);
            let i = ((y * w + x) * 4) as usize;
            v[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    v
}

/// Screen-tone tile: 45-degree halftone dots (white, alpha = dot), `cell` px period, dot radius `r` (0..0.7 cell).
pub fn tone_rgba(size: u32, cell: f32, r: f32) -> Vec<u8> {
    let mut v = vec![0u8; (size * size * 4) as usize];
    let rad = r * cell;
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // two interleaved square lattices = a 45-degree dot screen
            let d1 = {
                let (fx, fy) = ((px / cell).fract() - 0.5, (py / cell).fract() - 0.5);
                (fx * fx + fy * fy).sqrt() * cell
            };
            let d2 = {
                let (fx, fy) = ((px / cell + 0.5).fract() - 0.5, (py / cell + 0.5).fract() - 0.5);
                (fx * fx + fy * fy).sqrt() * cell
            };
            let a = (rad - d1.min(d2) + 0.5).clamp(0.0, 1.0);
            let i = ((y * size + x) * 4) as usize;
            v[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    v
}

fn image(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

fn abs(l: f32, t: f32, w: f32, h: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(l), top: Val::Px(t), width: Val::Px(w), height: Val::Px(h), ..default() }
}

pub fn setup_comic(mut commands: Commands, mut images: ResMut<Assets<Image>>, asset_server: Res<AssetServer>, level: Res<LevelInfo>, mut cx: ResMut<ComicFx>) {
    cx.era = era_for_year(level.era_year);
    cx.off = fx6_off();
    cx.impact_off = cx.off || env_on("CO_FX6_IMPACT_OFF");
    cx.hitstop_off = cx.impact_off || env_on("CO_FX6_HITSTOP_OFF");
    cx.border_off = cx.off || env_on("CO_FX6_BORDER_OFF");
    cx.hold = std::env::var("CO_FX6_HOLD").ok().and_then(|v| v.parse().ok()).unwrap_or(1u8).max(1);
    cx.hitstop_restore = 1.0;
    cx.true_invert = std::env::var("CO_FX6_TRUE_INVERT").map_or(true, |v| v != "0");
    cx.test_tone = std::env::var("CO_FX6_TEST_TONE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let wedge = images.add(image(128, 16, wedge_rgba(128, 16)));
    let tone = images.add(image(64, 64, tone_rgba(64, 8.0, 0.33)));
    // Impact panel fill (whole screen, under the focus lines; above the world, below the HUD cards).
    commands.spawn((abs(0.0, 0.0, 0.0, 0.0), BackgroundColor(Color::NONE), GlobalZIndex(2), Visibility::Hidden, ComicPanelFill));
    for i in 0..N_FOCUS {
        commands.spawn((abs(0.0, 0.0, 10.0, 2.0), ImageNode::new(wedge.clone()).with_color(Color::BLACK), Transform::default(), GlobalZIndex(3), Visibility::Hidden, ComicFocus(i)));
    }
    for i in 0..N_WHIP {
        commands.spawn((abs(0.0, 0.0, 10.0, 2.0), ImageNode::new(wedge.clone()).with_color(Color::BLACK), Transform::default(), GlobalZIndex(3), Visibility::Hidden, ComicWhip(i)));
    }
    // Screen-tone bands (top, bottom): tiled 45-degree dots, shown under combat stress (suppression / alarm).
    for i in 0..2 {
        commands.spawn((
            abs(0.0, 0.0, 10.0, 10.0),
            ImageNode { image: tone.clone(), color: Color::BLACK.with_alpha(0.0), image_mode: NodeImageMode::Tiled { tile_x: true, tile_y: true, stretch_value: 1.0 }, ..default() },
            GlobalZIndex(1),
            Visibility::Hidden,
            ComicTone(i),
        ));
    }
    // Panel border: cream gutter + ink rule round the viewport (4 gutters + 4 ink rules).
    for i in 0..8 {
        commands.spawn((abs(0.0, 0.0, 1.0, 1.0), BackgroundColor(Color::NONE), GlobalZIndex(1), Visibility::Hidden, ComicBorder(i)));
    }
    // Entrance cut-in: a small tilted inset panel with the era word.
    let font = asset_server.load(era_font(cx.era));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(260.0),
                height: Val::Px(120.0),
                border: UiRect::all(Val::Px(5.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.98, 0.89, 0.45)),
            BorderColor(Color::BLACK),
            Transform::default(),
            GlobalZIndex(6),
            Visibility::Hidden,
            ComicCutin,
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), TextFont { font, font_size: 30.0, ..default() }, TextColor(Color::BLACK), TextLayout::new_with_justify(JustifyText::Center), ComicCutinText));
        });
}

type FillQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut BackgroundColor, &'static mut Visibility), (With<ComicPanelFill>, Without<ComicBorder>, Without<ComicCutin>)>;
type FocusQ<'w, 's> = Query<'w, 's, (&'static ComicFocus, &'static mut Node, &'static mut ImageNode, &'static mut Transform, &'static mut Visibility), (Without<ComicWhip>, Without<ComicTone>, Without<ComicPanelFill>, Without<ComicCutin>)>;
type WhipQ<'w, 's> = Query<'w, 's, (&'static ComicWhip, &'static mut Node, &'static mut ImageNode, &'static mut Transform, &'static mut Visibility), (Without<ComicFocus>, Without<ComicTone>, Without<ComicPanelFill>, Without<ComicCutin>)>;
type ToneQ<'w, 's> = Query<'w, 's, (&'static ComicTone, &'static mut Node, &'static mut ImageNode, &'static mut Visibility), (Without<ComicFocus>, Without<ComicWhip>, Without<ComicPanelFill>, Without<ComicBorder>, Without<ComicCutin>)>;
type BorderQ<'w, 's> = Query<'w, 's, (&'static ComicBorder, &'static mut Node, &'static mut BackgroundColor, &'static mut Visibility), (Without<ComicPanelFill>, Without<ComicFocus>, Without<ComicWhip>, Without<ComicTone>, Without<ComicCutin>)>;
type CutinQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut Transform, &'static mut Visibility), (With<ComicCutin>, Without<ComicFocus>, Without<ComicWhip>, Without<ComicTone>, Without<ComicPanelFill>, Without<ComicBorder>)>;

fn vis(v: &mut Visibility, on: bool) {
    let want = if on { Visibility::Inherited } else { Visibility::Hidden };
    if *v != want {
        *v = want;
    }
}

fn set_box(n: &mut Node, l: f32, t: f32, w: f32, h: f32) {
    let (l, t, w, h) = (Val::Px(l), Val::Px(t), Val::Px(w), Val::Px(h));
    if n.left != l {
        n.left = l;
    }
    if n.top != t {
        n.top = t;
    }
    if n.width != w {
        n.width = w;
    }
    if n.height != h {
        n.height = h;
    }
}

fn hash(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Draw the overlay: impact frame (panel + focus lines), whip-pan speed lines, combat screen-tone bands, panel
/// border, entrance cut-in. Runs on REAL time (hit-stop and kill-cam must not stretch it).
#[allow(clippy::too_many_arguments)]
pub fn comic_overlay(
    real: Res<Time<Real>>,
    mut cx: ResMut<ComicFx>,
    res: (Res<Palette>, Res<SettingsView>, Res<CameraFx>, Res<MissionStatus>, Res<Time<Virtual>>, Res<Telemetry>),
    windows: Query<&Window>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut q: (FillQ, FocusQ, WhipQ, ToneQ, BorderQ, CutinQ, Query<&mut Text, With<ComicCutinText>>),
    mut frame: Local<u32>,
) {
    let (palette, settings, camfx, mission, virt, tel) = res;
    let (fill, focus, whip, tone, border, cutin, cut_text) = &mut q;
    let cx = &mut *cx;
    let Ok(win) = windows.single() else { return };
    let scr = Vec2::new(win.width(), win.height());
    *frame = frame.wrapping_add(1);
    let rdt = real.delta_secs().min(0.1);
    let hidden = cx.off || mission.briefing_open || camfx.cinematic > 0.5 || (virt.is_paused() && !cx.hitstop_active);
    let ry = tel.counters.get("camera_reticle_y").copied().unwrap_or(0.5).clamp(0.2, 0.8) as f32;
    let reticle = Vec2::new(scr.x * 0.5, scr.y * ry);
    let cam = cam.single().ok();
    let to_screen = |p: Vec3| -> Option<Vec2> {
        let (c, g) = cam?;
        ((p - g.translation()).dot(g.forward().as_vec3()) > 0.3).then(|| c.world_to_viewport(g, p).ok()).flatten()
    };
    // ---- E2 impact frame (timed in real milliseconds)
    let mut drew_impact = false;
    let mut lines_c = None;
    let mut line_paper = false;
    if let Some((kind, s, ms, n, pos)) = cx.impact {
        let k = impact_picture_in(ms, real.delta_secs() * 1000.0, n, cx.hold);
        if hidden || k.is_none() {
            cx.impact_ms_last = ms;
            cx.impact = None;
        } else if let Some(k) = k {
            let (mut col, paper_lines) = impact_look(k, n, kind, palette.ink, palette.paper);
            // R1 live (ink pass inverts the page itself): no UI ink panel on the negative frame, paper lines only
            if cx.true_invert && k == 0 {
                col = Color::NONE;
            }
            if let Ok((mut node, mut bg, mut v)) = fill.single_mut() {
                set_box(&mut node, 0.0, 0.0, scr.x, scr.y);
                if bg.0 != col {
                    bg.0 = col;
                }
                vis(&mut v, col.alpha() > 0.0);
            }
            lines_c = Some(pos.and_then(to_screen).unwrap_or(reticle).clamp(scr * 0.2, scr * 0.8));
            line_paper = paper_lines;
            // render host channel (messages-FX6 R1): ink inversion on the first impact frame(s)
            cx.post_invert = if k == 0 { 1.0 } else { 0.0 };
            drew_impact = true;
            cx.impact_drawn += 1;
            cx.impact = Some((kind, s, ms + real.delta_secs() * 1000.0, n, pos));
        }
    }
    // ---- P3: the blow, in real ms (the hit-stop must not stretch it)
    let mut blow_lines: Option<(f32, f32)> = None; // (share of the lines, follow 0..1)
    cx.breath = 0.0;
    if let Some(b) = cx.blow {
        let (dt, hold) = (real.delta_secs() * 1000.0, cx.hold.max(1) as f32);
        // as `impact_picture_in`: the picture due in the middle of this frame, but the first frame always shows the contact
        let at = if b.ms <= 0.0 { 0.0 } else { (b.ms + 0.5 * dt) / hold };
        let beat = brush::beat(at, b.strength, b.flash, &cx.blow_law);
        if hidden || beat == Beat::Over {
            cx.impact_ms_last = b.ms;
            cx.blow = None;
        } else {
            let neg = beat == Beat::Contact;
            let u = if let Beat::Follow(u) = beat { u } else { 1.0 };
            blow_lines = Some((brush::density(impulse_of(b.kind, b.strength), &cx.blow_law), u));
            cx.breath = u;
            lines_c = Some(b.pos.and_then(to_screen).unwrap_or(reticle).clamp(scr * 0.1, scr * 0.9));
            line_paper = neg;
            cx.post_invert = neg as u8 as f32;
            if neg && !cx.true_invert {
                if let Ok((mut node, mut bg, mut v)) = fill.single_mut() {
                    set_box(&mut node, 0.0, 0.0, scr.x, scr.y);
                    bg.0 = palette.ink.with_alpha(0.78);
                    vis(&mut v, true);
                }
            }
            drew_impact = neg;
            cx.impact_drawn += neg as u64;
            cx.blow = Some(Blow { ms: b.ms + dt, ..b });
        }
    } else if cx.gather > 0.02 && !hidden && settings.comic_panels && !cx.impact_off {
        // anticipation: few thin lines wait at the rim of the page
        lines_c = Some(cx.gather_at.and_then(to_screen).unwrap_or(reticle).clamp(scr * 0.1, scr * 0.9));
        blow_lines = Some((0.45, 0.45 * cx.gather));
    }
    if !drew_impact {
        cx.post_invert = 0.0;
        if let Ok((_, _, mut v)) = fill.single_mut() {
            vis(&mut v, false);
        }
    }
    cx.post_c = lines_c.map_or(Vec2::splat(0.5), |c| c / scr);
    // Entrance cut-in focus lines converge on the cut-in's world point for its first 0.5 s.
    let mut cut_on = None;
    if let Some((word, pos, age)) = cx.cutin {
        let age = age + rdt;
        if age > CUTIN_S || hidden {
            cx.cutin = None;
        } else {
            cx.cutin = Some((word, pos, age));
            cut_on = Some((word, pos, age));
            if lines_c.is_none() && age < 0.5 {
                lines_c = Some(to_screen(pos).unwrap_or(reticle).clamp(scr * 0.15, scr * 0.85));
            }
        }
    }
    if lines_c.is_some() {
        cx.focus_frames += 1;
    }
    let ink_col = palette.ink;
    let paper_col = palette.paper;
    for (f, mut node, mut img, mut tf, mut v) in focus.iter_mut() {
        let Some(c) = lines_c else {
            vis(&mut v, false);
            continue;
        };
        let j = hash(f.0 as u32, *frame / 2);
        let (mid, ang, len, th) = match blow_lines {
            // the lines a light blow lacks are missing here and there, not on one side
            Some((share, _)) if hash(f.0 as u32, 77) > share => {
                vis(&mut v, false);
                continue;
            }
            Some((_, u)) => blow_line(f.0, c, scr, j, u, &cx.blow_law),
            None => focus_line(f.0, N_FOCUS, c, scr, scr.y * 0.16, j),
        };
        set_box(&mut node, mid.x - len * 0.5, mid.y - th * 0.5, len, th);
        let r = Quat::from_rotation_z(ang);
        if tf.rotation != r {
            tf.rotation = r;
        }
        let col = if line_paper { paper_col } else { ink_col };
        if img.color != col {
            img.color = col;
        }
        vis(&mut v, true);
    }
    // ---- whip-pan speed lines (horizontal streaks on fast yaw)
    let yaw = cam.map(|(_, g)| {
        let f = g.forward().as_vec3();
        f.x.atan2(f.z)
    });
    let rate = match (yaw, cx.last_yaw) {
        (Some(y), Some(p)) if rdt > 1e-4 => {
            let mut d = y - p;
            if d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            }
            if d < -std::f32::consts::PI {
                d += std::f32::consts::TAU;
            }
            d / rdt
        }
        _ => 0.0,
    };
    cx.last_yaw = yaw;
    let target = ((rate.abs() - 2.5) / 3.0).clamp(0.0, 1.0);
    cx.whip += (target - cx.whip) * (1.0 - (-14.0 * rdt).exp());
    let whip_on = cx.whip > 0.08 && !hidden;
    if whip_on {
        cx.whip_frames += 1;
    }
    let side = if rate > 0.0 { 1.0 } else { -1.0 };
    for (w, mut node, mut img, mut tf, mut v) in whip.iter_mut() {
        if !whip_on {
            vis(&mut v, false);
            continue;
        }
        let j = hash(w.0 as u32 + 101, *frame / 2);
        let row = (w.0 as f32 + 0.5 + (j - 0.5) * 0.6) / N_WHIP as f32;
        // keep the reticle band free: rows 0.38-0.62 of the screen get no streak
        let y = if row < 0.5 { row * 0.76 } else { 0.62 + (row - 0.5) * 0.76 } * scr.y;
        let len = scr.x * (0.18 + 0.22 * j) * cx.whip;
        let th = (scr.y * 0.004).max(2.0) + (scr.y * 0.009) * cx.whip;
        // streaks trail on the side the view swings away from, tip pointing along the motion
        let x0 = if side > 0.0 { 0.0 } else { scr.x - len };
        set_box(&mut node, x0, y, len, th);
        let r = Quat::from_rotation_z(if side > 0.0 { std::f32::consts::PI } else { 0.0 });
        if tf.rotation != r {
            tf.rotation = r;
        }
        let col = ink_col.with_alpha(0.85);
        if img.color != col {
            img.color = col;
        }
        vis(&mut v, true);
    }
    // ---- combat screen-tone bands (suppression / alarm): dot screens creep in from the top and bottom edges
    let stress = camfx.suppression.max(if mission.alarm_raised { 0.25 } else { 0.0 }).max(cx.test_tone);
    cx.tone += (stress - cx.tone) * (1.0 - (-3.0 * rdt).exp());
    let tone_on = cx.tone > 0.05 && !hidden;
    let band = scr.y * (0.04 + 0.08 * cx.tone);
    for (t, mut node, mut img, mut v) in tone.iter_mut() {
        if !tone_on {
            vis(&mut v, false);
            continue;
        }
        let top = if t.0 == 0 { 0.0 } else { scr.y - band };
        set_box(&mut node, 0.0, top, scr.x, band);
        let col = match cx.era {
            Era::Pulp => Color::srgb(0.85, 0.15, 0.10),
            _ => ink_col,
        }
        .with_alpha((0.2 + 0.35 * cx.tone).min(0.5));
        if img.color != col {
            img.color = col;
        }
        vis(&mut v, true);
    }
    // ---- panel border: the screen IS a panel (cream gutter + ink rule); follows the "comic panels" setting
    let border_on = !cx.border_off && settings.comic_panels && !mission.briefing_open;
    let (g, rule) = ((scr.y * 0.008).max(4.0) * (1.0 + 1.6 * cx.breath), (scr.y * 0.0035).max(2.0));
    for (b, mut node, mut bg, mut v) in border.iter_mut() {
        if !border_on {
            vis(&mut v, false);
            continue;
        }
        let (l, t, w, h) = match b.0 {
            0 => (0.0, 0.0, scr.x, g),
            1 => (0.0, scr.y - g, scr.x, g),
            2 => (0.0, 0.0, g, scr.y),
            3 => (scr.x - g, 0.0, g, scr.y),
            4 => (g, g, scr.x - 2.0 * g, rule),
            5 => (g, scr.y - g - rule, scr.x - 2.0 * g, rule),
            6 => (g, g, rule, scr.y - 2.0 * g),
            _ => (scr.x - g - rule, g, rule, scr.y - 2.0 * g),
        };
        set_box(&mut node, l, t, w, h);
        let col = if b.0 < 4 { paper_col } else { ink_col };
        if bg.0 != col {
            bg.0 = col;
        }
        vis(&mut v, true);
    }
    // ---- entrance cut-in panel (slides in at the side of the entrance, tilted)
    if let Ok((mut node, mut tf, mut v)) = cutin.single_mut() {
        match cut_on {
            Some((word, pos, age)) => {
                let p = to_screen(pos).unwrap_or(Vec2::new(scr.x * 0.8, scr.y * 0.3));
                // on the entrance's side, mid height (between the top cards and the bottom cards at the jury size)
                let (pw, ph) = ((scr.x * 0.17).max(200.0), (scr.y * 0.11).max(90.0));
                if node.width != Val::Px(pw) {
                    node.width = Val::Px(pw);
                    node.height = Val::Px(ph);
                }
                let x = if p.x > scr.x * 0.5 { scr.x - pw - scr.x * 0.05 } else { scr.x * 0.05 };
                let y = scr.y * 0.45;
                let pop = if age < 0.12 { 0.4 + 0.75 * age / 0.12 } else if age > CUTIN_S - 0.25 { (1.0 - (age - (CUTIN_S - 0.25)) / 0.25).max(0.0) } else { 1.0 };
                if node.left != Val::Px(x) {
                    node.left = Val::Px(x);
                }
                if node.top != Val::Px(y) {
                    node.top = Val::Px(y);
                }
                tf.rotation = Quat::from_rotation_z(if x > scr.x * 0.5 { 0.06 } else { -0.06 });
                tf.scale = Vec3::splat(pop.min(1.15));
                let full = format!("{word}\n{}", cx.cutin_caption);
                for mut t in cut_text.iter_mut() {
                    if t.0 != full {
                        let _ = ph;
                        t.0 = full.clone();
                    }
                }
                vis(&mut v, true);
            }
            None => vis(&mut v, false),
        }
    }
}

/// E2 hit-stop: hold `Time<Virtual>` at `HITSTOP_SPEED` for the real time asked by `ComicFx`, then restore the
/// speed that was in effect (CAMERA5's kill-cam re-sets its own every frame). Networked sessions never hit-stop.
pub fn fx_hitstop(real: Res<Time<Real>>, mut vtime: ResMut<Time<Virtual>>, mut cx: ResMut<ComicFx>, args: Res<crate::cli::Args>) {
    let rdt = real.delta_secs().min(0.1);
    let networked = args.host.is_some() || args.join.is_some();
    if cx.hitstop_active {
        cx.hitstop_left -= rdt;
        if cx.hitstop_left <= 0.0 || networked || cx.hitstop_off {
            cx.hitstop_active = false;
            if (vtime.relative_speed() - HITSTOP_SPEED).abs() < 1e-4 {
                let r = cx.hitstop_restore;
                vtime.set_relative_speed(r);
            }
        } else if (vtime.relative_speed() - HITSTOP_SPEED).abs() > 1e-4 {
            // someone else changed it (kill-cam start): adopt theirs as the restore value
            cx.hitstop_restore = vtime.relative_speed();
            vtime.set_relative_speed(HITSTOP_SPEED);
        }
    } else if cx.hitstop_left > 0.0 && !networked && !cx.hitstop_off {
        // armed by `begin_impact`
        cx.hitstop_restore = vtime.relative_speed().max(0.05);
        vtime.set_relative_speed(HITSTOP_SPEED);
        cx.hitstop_active = true;
        cx.hitstops += 1;
        cx.hitstop_ms_last = cx.hitstop_left * 1000.0;
        cx.hitstop_ms_total += cx.hitstop_left as f64 * 1000.0;
    } else {
        cx.hitstop_left = 0.0;
    }
}

/// Decide an impact frame (cooldown) and arm the hit-stop. The page-wide flash itself also needs the `FlashBudget` (3 per
/// second, 1 s between impact frames); refused = hit-stop and camera punch without the flash. Returns the event to emit (None = skipped).
pub fn begin_impact(cx: &mut ComicFx, budget: &mut FlashBudget, now_real: f32, kind: ImpactKind, strength: f32, pos: Option<Vec3>, panels_on: bool) -> Option<ImpactFrame> {
    if cx.impact_off || !panels_on || now_real - cx.last_impact_real < IMPACT_COOLDOWN_S {
        return None;
    }
    cx.last_impact_real = now_real;
    let s = strength.clamp(0.0, 1.0);
    let flash = budget.ask(co_combat::flash::FlashKind::Impact, 1.0, now_real) > 0.0;
    if !w8_off("P3") {
        // without the flash the lines and the pause still tell the blow
        cx.blow = Some(Blow { kind, strength: s, ms: 0.0, flash, pos });
        cx.impact_frames += flash as u64;
        cx.impact_by_kind[impact_kind_index(kind)] += flash as u64;
    } else if flash {
        cx.impact = Some((kind, s, 0.0, impact_frames(s), pos));
        cx.impact_frames += 1;
        cx.impact_by_kind[impact_kind_index(kind)] += 1;
    }
    if !cx.hitstop_off && !cx.hitstop_active && now_real - cx.last_hitstop_real >= HITSTOP_COOLDOWN_S {
        cx.last_hitstop_real = now_real;
        cx.hitstop_left = if w8_off("P3") { hitstop_s(s) } else { brush::pause_ms(s, &cx.blow_law) / 1000.0 };
    }
    Some(ImpactFrame { kind, strength: s, pos })
}

pub fn comic_telemetry(cx: Res<ComicFx>, mut tel: ResMut<Telemetry>) {
    tel.set("fx_era", cx.era.index() as f64);
    tel.set("fx_impact_frames", cx.impact_frames as f64);
    tel.set("fx_impact_headshot", cx.impact_by_kind[0] as f64);
    tel.set("fx_impact_bighit", cx.impact_by_kind[1] as f64);
    tel.set("fx_impact_explosion", cx.impact_by_kind[2] as f64);
    tel.set("fx_impact_kick", cx.impact_by_kind[3] as f64);
    tel.set("fx_impact_robot", cx.impact_by_kind[4] as f64);
    tel.set("fx_impact_drawn", cx.impact_drawn as f64);
    tel.set("fx_impact_ms", cx.impact_ms_last as f64);
    tel.set("fx_impact_on", (cx.impact.is_some() || cx.blow.is_some()) as u8 as f64);
    tel.set("paint8_gather", cx.gather as f64);
    tel.set("paint8_breath", cx.breath as f64);
    tel.set("fx_hitstops", cx.hitstops as f64);
    tel.set("fx_hitstop_ms", cx.hitstop_ms_last as f64);
    tel.set("fx_hitstop_ms_total", cx.hitstop_ms_total);
    tel.set("fx_hitstop_active", cx.hitstop_active as u8 as f64);
    tel.set("fx_focus_frames", cx.focus_frames as f64);
    tel.set("fx_whip_frames", cx.whip_frames as f64);
    tel.set("fx_whip", cx.whip as f64);
    tel.set("fx_tone", cx.tone as f64);
    tel.set("fx_cutins", cx.cutins as f64);
    tel.set("fx_era_words", cx.era_words as f64);
    tel.set("fx6_off", cx.off as u8 as f64);
    tel.set("fx_post_invert", cx.post_invert as f64);
    tel.set("fx_post_cx", cx.post_c.x as f64);
    tel.set("fx_post_cy", cx.post_c.y as f64);
    tel.set("fx_post_shimmer", cx.post_shimmer as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eras_follow_the_canon_years() {
        assert_eq!(era_for_year(1954), Era::LigneClaire);
        assert_eq!(era_for_year(1963), Era::LigneClaire);
        assert_eq!(era_for_year(1968), Era::Pulp);
        assert_eq!(era_for_year(1985), Era::Pulp);
        assert_eq!(era_for_year(1988), Era::Manga);
        assert_eq!(era_for_year(1997), Era::Manga);
        assert_eq!(era_for_year(2010), Era::GraphicNovel);
        assert_eq!(era_for_year(2014), Era::GraphicNovel);
        // every CANON mission maps to an era, and all four eras are used
        let mut used = std::collections::HashSet::new();
        for c in co_world::CANON.iter() {
            used.insert(era_for_year(c.1));
        }
        assert_eq!(used.len(), 4);
    }

    #[test]
    fn every_event_has_a_word_in_every_era_and_eras_differ() {
        for ev in all_sfx() {
            let words: Vec<&str> = Era::ALL.iter().map(|e| era_word(*e, ev, 0)).collect();
            for w in &words {
                assert!(!w.is_empty(), "{ev:?}");
            }
            let distinct: std::collections::HashSet<_> = words.iter().collect();
            assert!(distinct.len() >= 3, "{ev:?} letters the same in most eras: {words:?}");
        }
        // library size: >= 4 eras x 28 events x 1-3 variants
        let mut all = std::collections::HashSet::new();
        for e in Era::ALL {
            for ev in all_sfx() {
                for s in 0..3 {
                    all.insert(era_word(e, ev, s));
                }
            }
        }
        assert!(all.len() >= 150, "{} distinct words", all.len());
    }

    #[test]
    fn shot_words_by_era_keep_the_class_rules() {
        for e in Era::ALL {
            // a revolver never bursts, suppressed is quiet, a rifle is not a pistol
            assert_eq!(era_shot_word(e, WClass::Revolver, false, true), era_shot_word(e, WClass::Revolver, false, false));
            assert_ne!(era_shot_word(e, WClass::Rifle, false, false), era_shot_word(e, WClass::Pistol, false, false));
            assert!(era_shot_word(e, WClass::Smg, true, true).len() <= 4);
        }
        assert_eq!(era_shot_word(Era::Manga, WClass::Pistol, false, false), "BAKYUN!");
        assert_eq!(era_shot_word(Era::GraphicNovel, WClass::Rifle, false, true), "rak-rak-rak");
    }

    #[test]
    fn manga_inverts_paper_words_and_noir_mutes_colour() {
        let (paper, ink) = (Color::srgb(0.95, 0.92, 0.84), Color::srgb(0.08, 0.07, 0.1));
        assert_eq!(era_colors(Era::Manga, paper, ink), (ink, paper));
        // the player's yellow shot word keeps its colour in manga
        let y = Color::srgb(0.98, 0.8, 0.2);
        assert_eq!(era_colors(Era::Manga, y, ink).0, y);
        let red = Color::srgb(0.85, 0.15, 0.1).to_srgba();
        let m = era_colors(Era::GraphicNovel, Color::from(red), ink).0.to_srgba();
        assert!(m.red - m.green < red.red - red.green);
        assert_eq!(era_colors(Era::Pulp, paper, ink), (paper, ink));
    }

    #[test]
    fn impact_frames_are_two_to_four_and_hitstop_short() {
        assert_eq!(impact_frames(0.0), 2);
        assert_eq!(impact_frames(0.5), 3);
        assert_eq!(impact_frames(1.0), 4);
        assert!(hitstop_s(1.0) <= 0.09 + 1e-6 && hitstop_s(0.0) >= 0.04 - 1e-6);
        let mut cx = ComicFx { hold: 1, ..default() };
        let mut b = FlashBudget::default();
        assert!(begin_impact(&mut cx, &mut b, 1.0, ImpactKind::Headshot, 1.0, None, true).is_some());
        assert!(cx.hitstop_left > 0.0);
        // cooldown
        assert!(begin_impact(&mut cx, &mut b, 1.1, ImpactKind::Kick, 1.0, None, true).is_none());
        assert!(begin_impact(&mut cx, &mut b, 1.5, ImpactKind::Kick, 1.0, None, true).is_some());
        // settings / kill switch
        assert!(begin_impact(&mut cx, &mut b, 3.0, ImpactKind::Kick, 1.0, None, false).is_none());
        cx.impact_off = true;
        assert!(begin_impact(&mut cx, &mut b, 5.0, ImpactKind::Kick, 1.0, None, true).is_none());
        // 0.5 s after the first one: hit-stop and punch, but no second page flash (1 s rule).
        assert_eq!((cx.impact_frames, b.refused), (1, 1));
    }

    #[test]
    fn impact_frames_last_the_same_time_at_any_frame_rate() {
        for n in 2..=4u8 {
            for fps in [20.0f32, 30.0, 60.0, 120.0, 240.0] {
                let (mut ms, mut seen) = (0.0, vec![]);
                while let Some(k) = impact_picture_in(ms, 1000.0 / fps, n, 1) {
                    seen.push(k);
                    ms += 1000.0 / fps;
                }
                let want = IMPACT_PICTURE_MS * n as f32;
                assert_eq!(seen[0], 0, "the negative is always seen");
                assert!((ms - want).abs() <= 500.0 / fps + 0.01, "{n} at {fps}: {ms} ms, wanted {want}");
            }
        }
        assert_eq!((impact_picture(23.0, 4, 1), impact_picture(23.0, 4, 8), impact_picture(88.0, 4, 1)), (Some(1), Some(0), None));
    }

    #[test]
    fn impact_frame_sequence_inverts_then_flashes() {
        let (ink, paper) = (Color::BLACK, Color::WHITE);
        let (c0, p0) = impact_look(0, 4, ImpactKind::Headshot, ink, paper);
        let (c1, p1) = impact_look(1, 4, ImpactKind::Headshot, ink, paper);
        assert!(p0 && !p1, "frame 0 = paper lines on ink, frame 1 = ink lines on paper");
        assert!(c0.to_srgba().red < 0.1 && c1.to_srgba().red > 0.9);
        assert_eq!(impact_look(3, 4, ImpactKind::Kick, ink, paper).0.alpha(), 0.0);
    }

    #[test]
    fn focus_lines_leave_the_centre_clear() {
        let scr = Vec2::new(1600.0, 900.0);
        let c = Vec2::new(800.0, 450.0);
        for i in 0..N_FOCUS {
            let (mid, ang, len, _) = focus_line(i, N_FOCUS, c, scr, 140.0, 0.3);
            let d = Vec2::new(ang.cos(), ang.sin());
            let inner = mid - d * len * 0.5;
            assert!(inner.distance(c) >= 140.0 * 0.85 - 1.0, "{i}: {}", inner.distance(c));
        }
    }

    #[test]
    fn paint8_blow_lines_end_before_the_contact_and_start_off_the_page() {
        let (scr, law) = (Vec2::new(1600.0, 900.0), BlowLaw::default());
        for c in [Vec2::new(800.0, 450.0), Vec2::new(160.0, 810.0)] {
            for i in 0..N_FOCUS {
                for (j, u) in [(0.0, 1.0), (1.0, 1.0), (0.4, 0.2), (0.0, 0.0)] {
                    let (mid, ang, len, th) = blow_line(i, c, scr, j, u, &law);
                    let d = Vec2::new(ang.cos(), ang.sin());
                    assert!((mid - d * len * 0.5).distance(c) >= 0.12 * scr.y, "line {i} touches the contact");
                    let out = mid + d * len * 0.5;
                    assert!(out.x < 0.0 || out.y < 0.0 || out.x > scr.x || out.y > scr.y, "line {i} starts on the page: {out}");
                    assert!((1.0..30.0).contains(&th));
                }
            }
        }
    }

    #[test]
    fn paint8_two_blows_in_half_a_second_flash_once_but_both_draw_lines() {
        let mut cx = ComicFx { hold: 1, ..default() };
        let mut b = FlashBudget::default();
        begin_impact(&mut cx, &mut b, 1.0, ImpactKind::Kick, 0.75, None, true);
        assert!(cx.blow.unwrap().flash && (0.05..=0.11).contains(&cx.hitstop_left));
        begin_impact(&mut cx, &mut b, 1.5, ImpactKind::Kick, 0.75, None, true);
        assert!(!cx.blow.unwrap().flash);
        // REDUCE FLASHES: never a negative, always the lines
        let (mut cx, mut b) = (ComicFx { hold: 1, ..default() }, FlashBudget::default());
        b.reduce = true;
        begin_impact(&mut cx, &mut b, 1.0, ImpactKind::Explosion, 1.0, None, true);
        assert!(!cx.blow.unwrap().flash && cx.impact_frames == 0);
    }

    #[test]
    fn sprites_are_well_formed() {
        let w = wedge_rgba(64, 16);
        assert_eq!(w.len(), 64 * 16 * 4);
        // tip transparent at the left, solid at the right centre
        assert!(w[(8 * 64) as usize * 4 + 3] < 128);
        assert_eq!(w[((8 * 64 + 63) * 4 + 3) as usize], 255);
        let t = tone_rgba(32, 8.0, 0.33);
        let cover = t.chunks(4).filter(|p| p[3] > 128).count() as f32 / (32.0 * 32.0);
        assert!((0.3..0.8).contains(&cover), "{cover}");
    }
}
