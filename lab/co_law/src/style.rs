//! G4 E2 B8 A8 G2: one identity per level, as data. Owner: STYLE. Pure, no I/O.
//!
//! Colours, lettering and spellings ship per DECADE today (`palette::era_palette`, `comic::era_for_year`), so two levels of one decade
//! print alike. `ALL` keeps the shipped look for one of them and gives the other its own. `distance` proves no two rows are alike.
//! The four alert colours and the health red are the SAME on every level: they carry meaning. A level may change their shape only.
use crate::ground::{place_of, Ground};
use crate::ink::{Ink, SkyStyle};
use crate::tunable;
use crate::words::bare;

/// Display sRGB, 0..1 each.
pub type Rgb = [f32; 3];

tunable!(StyleLaw, "style", {
    colour_full = 0.16, 0.05, 0.60, "OKLab", "two palettes must lie further apart to count as fully different";
    k_colour = 1.0, 0.25, 4.0, "x", "colour weighs more when levels are compared";
    k_form = 1.0, 0.25, 4.0, "x", "tone, border, letters and skins weigh more";
    k_voice = 1.0, 0.25, 4.0, "x", "sound spellings weigh more";
    k_world = 1.0, 0.25, 4.0, "x", "props, weapons, men and flags weigh more";
    text_contrast = 3.0, 1.5, 7.0, "ratio", "accent text is printed darker on the paper";
    grid_ink = 0.22, 0.08, 0.40, "ratio", "the printed face of the radar shows more, men and walls stand out less";
    cut_min_px = 44.0, 24.0, 120.0, "px", "fewer words wear snow, drips or stencil bridges (letter height at 1080p)";
});

// ---------------------------------------------------------------- colour laws

fn clean(c: Rgb) -> Rgb { c.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }) }
pub fn linear(c: Rgb) -> Rgb { clean(c).map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }) }
fn encode(c: Rgb) -> Rgb { clean(c).map(|v| if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) }
/// Relative luminance 0..1.
pub fn luma(c: Rgb) -> f32 { let l = linear(c); 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] }
/// WCAG contrast, 1..21.
pub fn contrast(a: Rgb, b: Rgb) -> f32 { let (x, y) = (luma(a), luma(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }
pub fn oklab(c: Rgb) -> Rgb {
    let [r, g, b] = linear(c);
    let l = (0.41222147 * r + 0.53633254 * g + 0.051445995 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt();
    [0.21045426 * l + 0.7936178 * m - 0.004072047 * s, 1.9779985 * l - 2.4285922 * m + 0.4505937 * s, 0.025904037 * l + 0.78277177 * m - 0.80867577 * s]
}
/// Perceived difference (OKLab distance): 0 the same, about 0.02 just visible, at most about 1.
pub fn delta_e(a: Rgb, b: Rgb) -> f32 { let (p, q) = (oklab(a), oklab(b)); (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f32>().sqrt() }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye { Normal, Protan, Deutan, Tritan }
impl Eye { pub const ALL: [Eye; 4] = [Eye::Normal, Eye::Protan, Eye::Deutan, Eye::Tritan]; }
/// The colour as this eye sees it (Machado, Oliveira, Fernandes 2009, full severity, on linear light). 0..1 each.
pub fn seen(c: Rgb, eye: Eye) -> Rgb {
    let m: [[f32; 3]; 3] = match eye {
        Eye::Normal => return clean(c),
        Eye::Protan => [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
        Eye::Deutan => [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
        Eye::Tritan => [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
    };
    let l = linear(c);
    encode(m.map(|r| r[0] * l[0] + r[1] * l[1] + r[2] * l[2]))
}

/// Grey, yellow, orange, red = `Level::Noticed..OpenFire`, on a track of level INK. Level accents may come close to them, so no accent is ever used on the rings. The shape that doubles the colour is `radar::teeth`.
pub const ALERT: [Rgb; 4] = [[0.60, 0.61, 0.64], [1.0, 0.88, 0.12], [1.0, 0.58, 0.04], [0.90, 0.28, 0.18]];
/// Health segments. Darker and colder than the alert red; a lost segment shows PAPER (on ink a red-blind player could not tell full from lost: 1.5:1).
pub const HEALTH: Rgb = [0.62, 0.02, 0.20];
/// Accent as TEXT on this paper: the same hue moved toward black (or white on dark paper) just until `text_contrast` holds.
/// Light or dark paper only: on mid grey 7:1 does not exist and black or white is returned.
pub fn legible(c: Rgb, paper: Rgb, law: &StyleLaw) -> Rgb {
    let (c, paper) = (clean(c), clean(paper));
    let end = if contrast(paper, [0.0; 3]) >= contrast(paper, [1.0; 3]) { 0.0 } else { 1.0 };
    let at = |t: f32| c.map(|v| v + (end - v) * t);
    if contrast(c, paper) >= law.text_contrast { return c; }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        // A colour on the far side of the paper first loses contrast; only the near side of `end` may stop the search.
        let past = if end == 0.0 { luma(at(mid)) < luma(paper) } else { luma(at(mid)) > luma(paper) };
        if past && contrast(at(mid), paper) >= law.text_contrast { hi = mid } else { lo = mid }
    }
    at(hi)
}

/// Colour of the printed grid. It is decoration, so it stays far weaker than walls, men and N, which use the full ink.
pub fn grid_colour(d: &Identity, law: &StyleLaw) -> Rgb {
    let (fg, bg) = if d.radar.negative { (d.paper, d.ink) } else { (d.ink, d.paper) };
    std::array::from_fn(|i| bg[i] + (fg[i] - bg[i]) * law.grid_ink)
}
/// The cut a word of this height (px at 1080p) may wear: small words are plain, or bridges and drips eat the letters.
pub fn cut_at(l: &Letters, px: f32, law: &StyleLaw) -> Cut { if px >= law.cut_min_px { l.cut } else { Cut::Solid } }
/// Fill of a word: a cut without an ink contour has only its colour to stand on, so it takes the legible one.
pub fn word_fill(d: &Identity, accent: Rgb, px: f32, law: &StyleLaw) -> Rgb {
    if matches!(cut_at(&d.letters, px, law), Cut::Solid | Cut::Worn | Cut::DryBrush) { legible(accent, d.paper, law) } else { accent }
}

// ---------------------------------------------------------------- the row

/// Printed pattern: INK's family, period in px at 1080p, angle in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone { pub ink: Ink, pub px: f32, pub deg: f32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif { Plain, Dash, Teeth, Rope, Rivets, Scallop, Ticks, Brush, Holes, Tiles, Slash, Torn, Rail }
/// Panel border, px at 1080p: outer line, inner line (0 = none), gap, corner radius (negative = cut corner), and what runs in the gap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border { pub outer: f32, pub inner: f32, pub gap: f32, pub corner: f32, pub motif: Motif }
/// Files in `assets/fonts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face { ComicNeueBold, ShantellBold, ShantellExtraBold, Bangers, PermanentMarker, SpecialElite, Anton }
impl Face {
    pub fn file(self) -> &'static str {
        match self {
            Face::ComicNeueBold => "ComicNeue-Bold.ttf", Face::ShantellBold => "ShantellSans-InformalBold.ttf",
            Face::ShantellExtraBold => "ShantellSans-InformalExtraBold.ttf", Face::Bangers => "Bangers-Regular.ttf",
            Face::PermanentMarker => "PermanentMarker-Regular.ttf", Face::SpecialElite => "SpecialElite-Regular.ttf", Face::Anton => "Anton-Regular.ttf",
        }
    }
}
/// What is done to the letter after the font: all of it is arithmetic on the distance field the letter pass already has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut { Solid, Stencil, SnowCap, DryBrush, Shadow, Hollow, Drip, Speed, Halo, Worn, Frost }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters { pub face: Face, pub cut: Cut, pub wide: f32, pub slant_deg: f32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grid { Target, Compass, Sundial, Sweep, Rhumbs, Tracks, Plan, Contours, Pixels, Lattice, Star, Orbits, Clock }
/// Printed face of the radar disc, in `grid_colour`. No filled dots, no room outlines, no wedge: those shapes mean men, walls, cones.
/// `ticks` round the rim; `negative` = paper lines on an ink disc. Size, alpha and arcs are RADAR's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadarSkin { pub what: &'static str, pub grid: Grid, pub ticks: u8, pub negative: bool }
/// Shape of one health segment. Count, fill and colour are VITALS' and `HEALTH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segment { Dash, Icicle, Pearl, Lamp, Float, Sleeper, Rivet, Leaf, Pixel, Lantern, Tile, Gauge, Cartridge }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop { pub what: &'static str, pub kinds: [&'static str; 3], pub new: bool }
/// Equal bands from the top (`upright` = from the staff); one band = one field. The emblem is in the name and still has to be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flag { pub what: &'static str, pub bands: &'static [Rgb], pub upright: bool, pub new: bool }
/// A8: how one knows this level's guard in black silhouette, by what he does, and by the mark drawn over his head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Man { pub outline: &'static str, pub habit: &'static str, pub mark: &'static str }
/// Order of `Identity::voice`. All but `Burst` are cues of `co_core::CueId`.
pub const CUES: [&str; 8] = ["Shot", "Burst", "SoftShot", "Blast", "Crash", "Metal", "Step", "Hurt"];

#[derive(Clone, Copy, Debug)]
pub struct Identity {
    pub id: u32, pub year: u32, pub place: &'static str, pub sky: &'static str,
    pub paper: Rgb, pub ink: Rgb,
    /// Hot, bright, cool: the roles the HUD already gives them.
    pub accents: [Rgb; 3],
    pub tone: Tone, pub border: Border, pub letters: Letters,
    /// LOCAL spelling per cue (wave 6 bracket form); the owner's own words keep every second turn.
    pub voice: [&'static str; 8],
    pub radar: RadarSkin, pub health: Segment,
    pub props: [Prop; 3],
    /// Guards' weapons (catalogue ids): sidearm, close, rifle, long.
    pub arms: [&'static str; 4],
    pub man: Man, pub flags: [Flag; 2], pub stars: Option<SkyStyle>,
}
impl Identity { pub fn ground(&self) -> Ground { place_of(self.id).kind } }
pub fn identity(id: u32) -> Option<&'static Identity> { ALL.iter().find(|d| d.id == id) }

// ---------------------------------------------------------------- distance
/// How different two levels are, each 0 (same) to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Distance { pub colour: f32, pub form: f32, pub voice: f32, pub world: f32, pub total: f32 }
fn share(v: &[bool]) -> f32 { v.iter().filter(|b| **b).count() as f32 / v.len().max(1) as f32 }
/// Share of the names of both lists that only one of them has. A name written twice counts once, an empty one not at all.
fn apart(a: &[&'static str], b: &[&'static str]) -> f32 {
    let set = |v: &[&'static str]| v.iter().copied().filter(|x| !x.is_empty()).collect::<std::collections::BTreeSet<_>>();
    let (a, b) = (set(a), set(b));
    let (both, any) = (a.intersection(&b).count(), a.union(&b).count());
    if any == 0 { 0.0 } else { 1.0 - both as f32 / any as f32 }
}
pub fn distance(a: &Identity, b: &Identity, eye: Eye, law: &StyleLaw) -> Distance {
    let de = |x: Rgb, y: Rgb| delta_e(seen(x, eye), seen(y, eye));
    // Accents are compared by role: the hot one is always the hot one on the page.
    let mean = 0.35 * de(a.paper, b.paper) + 0.15 * de(a.ink, b.ink) + (0..3).map(|i| de(a.accents[i], b.accents[i])).sum::<f32>() / 6.0;
    let colour = (mean / law.colour_full.max(1e-3)).clamp(0.0, 1.0);
    let turn = (a.tone.deg - b.tone.deg).rem_euclid(180.0);
    let form = share(&[
        a.tone.ink != b.tone.ink || turn.min(180.0 - turn) >= 15.0 || (a.tone.px - b.tone.px).abs() >= 2.0,
        a.border.motif != b.border.motif, a.letters.face != b.letters.face, a.letters.cut != b.letters.cut,
        a.radar.grid != b.radar.grid, a.health != b.health,
    ]);
    let voice = share(&std::array::from_fn::<bool, 8, _>(|i| bare(a.voice[i]).to_uppercase() != bare(b.voice[i]).to_uppercase()));
    let names = |d: &Identity| d.props.map(|p| p.what);
    let flags = |d: &Identity| d.flags.map(|f| f.what);
    let world = (apart(&names(a), &names(b)) + apart(&a.arms, &b.arms) + apart(&flags(a), &flags(b))
        + share(&[a.man.outline != b.man.outline, a.man.habit != b.man.habit, a.man.mark != b.man.mark, a.ground() != b.ground()])) / 4.0;
    let k = [law.k_colour, law.k_form, law.k_voice, law.k_world];
    let total = [colour, form, voice, world].iter().zip(k).map(|(v, k)| v * k).sum::<f32>() / k.iter().sum::<f32>().max(1e-3);
    Distance { colour, form, voice, world, total: total.clamp(0.0, 1.0) }
}

// ---------------------------------------------------------------- the table

const fn t(ink: Ink, px: f32, deg: f32) -> Tone { Tone { ink, px, deg } }
const fn b(outer: f32, inner: f32, gap: f32, corner: f32, motif: Motif) -> Border { Border { outer, inner, gap, corner, motif } }
const fn l(face: Face, cut: Cut, wide: f32, slant_deg: f32) -> Letters { Letters { face, cut, wide, slant_deg } }
const fn r(what: &'static str, grid: Grid, ticks: u8, negative: bool) -> RadarSkin { RadarSkin { what, grid, ticks, negative } }
/// Shipped prop / new prop, with its variations.
const fn p(what: &'static str, kinds: [&'static str; 3]) -> Prop { Prop { what, kinds, new: false } }
const fn n(what: &'static str, kinds: [&'static str; 3]) -> Prop { Prop { what, kinds, new: true } }
const fn f(what: &'static str, bands: &'static [Rgb], upright: bool, new: bool) -> Flag { Flag { what, bands, upright, new } }
const fn m(outline: &'static str, habit: &'static str, mark: &'static str) -> Man { Man { outline, habit, mark } }
const RED: Rgb = [0.80, 0.10, 0.12];
const WHITE: Rgb = [0.96, 0.96, 0.94];
const BLUE: Rgb = [0.10, 0.20, 0.55];
const BLACK: Rgb = [0.07, 0.07, 0.08];
const GOLD: Rgb = [0.95, 0.75, 0.15];
const GREEN: Rgb = [0.05, 0.42, 0.22];

#[rustfmt::skip]
pub const ALL: [Identity; 13] = [
    Identity { id: 0, year: 1965, place: "Proving Ground", sky: "day, clear",
        paper: [0.86, 0.77, 0.58], ink: [0.10, 0.13, 0.07], accents: [[0.58, 0.18, 0.14], [0.95, 0.86, 0.45], [0.36, 0.44, 0.22]],
        tone: t(Ink::Dots, 7.0, 45.0), border: b(4.0, 0.0, 0.0, 0.0, Motif::Holes), letters: l(Face::ComicNeueBold, Cut::Stencil, 1.00, 0.0),
        voice: ["B(A)NG", "RAT-TAT", "PH(U)T", "WH(A)M", "SM(A)SH", "P(I)NG", "TR(A)MP", "(OW)"],
        radar: r("rings of a pasteboard target", Grid::Target, 8, false), health: Segment::Dash,
        props: [p("quonset hut", ["closed", "door open", "half built"]), p("target silhouette", ["whole", "shot through", "fallen"]), n("instructor's blackboard", ["drill plan", "scores", "wiped"])],
        arms: ["p9", "smg9s", "ar762", "sn762"], man: m("round green helmet, sleeves rolled", "drops the magazine and stretches", "chalk tick"),
        flags: [f("red range flag", &[RED], false, false), f("orange and white windsock", &[[0.95, 0.45, 0.10], WHITE, [0.95, 0.45, 0.10]], true, false)], stars: None },
    Identity { id: 1, year: 1954, place: "Werfen, Austria", sky: "winter night, snow",
        paper: [0.93, 0.88, 0.76], ink: [0.13, 0.10, 0.08], accents: [[0.70, 0.27, 0.20], [0.82, 0.66, 0.32], [0.32, 0.42, 0.46]],
        tone: t(Ink::Engraving, 5.0, 15.0), border: b(3.0, 1.5, 5.0, 0.0, Motif::Scallop), letters: l(Face::ComicNeueBold, Cut::SnowCap, 1.05, 0.0),
        voice: ["P(E)NG", "RA-TA", "PF(F)", "W(U)MM", "KL(I)RR", "B(I)MM", "KN(I)RSCH", "(AU)"],
        radar: r("brass field compass, frost at the rim", Grid::Compass, 32, false), health: Segment::Icicle,
        props: [p("cable car", ["cabin", "goods platform", "iced, stopped"]), p("snowy pine", ["straight", "bent by snow", "broken top"]), n("alarm bell", ["gate bell", "chapel bell", "hand bell"])],
        arms: ["p9", "smg9s", "br762", "br762"], man: m("ski cap and long greatcoat", "warms his hands at the brazier", "ringing bell"),
        flags: [f("grey raven pennant", &[[0.42, 0.44, 0.46], BLACK, [0.42, 0.44, 0.46]], false, true), f("Austria, red white red", &[RED, WHITE, RED], false, true)], stars: Some(SkyStyle::Engraving) },
    Identity { id: 2, year: 1959, place: "Cap Ferrat, France", sky: "summer dusk, clear",
        paper: [0.99, 0.89, 0.83], ink: [0.20, 0.07, 0.14], accents: [[0.80, 0.14, 0.42], [0.96, 0.72, 0.30], [0.20, 0.42, 0.70]],
        tone: t(Ink::Wash, 14.0, 30.0), border: b(2.0, 0.0, 0.0, 14.0, Motif::Brush), letters: l(Face::ShantellBold, Cut::DryBrush, 1.00, -8.0),
        voice: ["P(A)N", "TAC-TAC", "PF(U)T", "B(OU)M", "CR(A)C", "D(I)NG", "C(R)IS", "A(I)E"],
        radar: r("garden sundial", Grid::Sundial, 12, false), health: Segment::Pearl,
        props: [p("parasol", ["open, striped", "closed", "blown over"]), p("terracotta urn", ["lemon tree", "oleander", "cracked"]), n("paper garden lantern", ["round", "long", "burnt out"])],
        arms: ["p765", "smg9s", "sg12d", "sn762"], man: m("white dinner jacket, bow tie", "leans on the wall and smokes", "raised eyebrow"),
        flags: [f("France, tricolour", &[BLUE, WHITE, RED], true, true), f("party pennants on a string", &[[0.98, 0.78, 0.30], WHITE, [0.85, 0.35, 0.50]], true, true)], stars: None },
    Identity { id: 3, year: 1963, place: "Kingfisher Cay, Jamaica", sky: "spring day, clear",
        paper: [0.98, 0.95, 0.86], ink: [0.05, 0.05, 0.08], accents: [[0.95, 0.20, 0.25], [1.00, 0.80, 0.10], [0.10, 0.55, 0.85]],
        tone: t(Ink::Dots, 9.0, 75.0), border: b(3.0, 3.0, 3.0, 0.0, Motif::Plain), letters: l(Face::ComicNeueBold, Cut::Shadow, 1.10, -10.0),
        voice: ["CR(A)CK", "BR(A)P", "P(U)FF", "WH(OO)M", "CR(A)SH", "CL(A)NG", "F(S)H", "(UR)GH"],
        radar: r("radar scope with its beam", Grid::Sweep, 36, true), health: Segment::Lamp,
        props: [p("radar dish", ["turning", "parked", "burnt"]), p("control console", ["reels", "dials", "smashed"]), n("decontamination shower", ["dry", "running", "curtain torn"])],
        arms: ["p9", "smg9s", "ar762", "sn762"], man: m("white overall and hard hat", "sits with one boot off", "flashing hat lamp"),
        flags: [f("Jamaica, gold saltire on green and black", &[GREEN, GOLD, GREEN], false, true), f("Obsidian black lozenge", &[WHITE, BLACK, WHITE], true, true)], stars: None },
    Identity { id: 4, year: 1968, place: "Port Hercule, Monaco", sky: "summer night, clear",
        paper: [0.86, 0.94, 0.91], ink: [0.02, 0.12, 0.14], accents: [[0.62, 0.08, 0.34], [1.00, 0.74, 0.32], [0.05, 0.50, 0.52]],
        tone: t(Ink::Engraving, 7.0, 90.0), border: b(2.0, 2.0, 8.0, 10.0, Motif::Rope), letters: l(Face::Bangers, Cut::Hollow, 1.05, -6.0),
        voice: ["SB(A)NG", "TRATATA", "ZW(I)P", "SB(A)M", "CR(A)SC", "DL(I)N", "T(O)C", "(AH)I"],
        radar: r("sea chart with rhumb lines", Grid::Rhumbs, 16, false), health: Segment::Float,
        props: [p("mooring bollard", ["bare", "rope round it", "gull on top"]), p("deck chair", ["open", "folded", "jacket on it"]), n("champagne table", ["full", "half drunk", "overturned"])],
        arms: ["p765", "smg9c", "sg12p", "sn762"], man: m("sailor collar, or slim dark suit", "cigar and toast at the rail", "shark fin"),
        flags: [f("Monaco ensign", &[RED, WHITE], false, false), f("string of signal flags", &[BLUE, GOLD, RED], true, true)], stars: Some(SkyStyle::Constellations) },
    Identity { id: 5, year: 1972, place: "East Berlin", sky: "autumn night, fog",
        paper: [0.80, 0.80, 0.72], ink: [0.07, 0.09, 0.11], accents: [[0.55, 0.20, 0.10], [1.00, 0.58, 0.18], [0.16, 0.42, 0.34]],
        tone: t(Ink::Dots, 6.0, 0.0), border: b(5.0, 0.0, 0.0, -10.0, Motif::Rail), letters: l(Face::Anton, Cut::Stencil, 0.95, 0.0),
        voice: ["KN(A)LL", "TACK-TACK", "TSCH(K)", "KR(A)CH", "SPL(I)TT", "KL(A)NK", "SCH(A)RR", "(U)FF"],
        radar: r("track diagram of the signal box", Grid::Tracks, 4, false), health: Segment::Sleeper,
        props: [p("goods wagon", ["closed", "door ajar", "chalk marked"]), p("sodium lamp", ["lit", "flickering", "dead"]), n("loudspeaker mast", ["single horn", "double horn", "cut wire"])],
        arms: ["p9", "smg9c", "ar762", "sn762"], man: m("peaked cap, belted greatcoat", "one match, two cigarettes", "red signal lamp"),
        flags: [f("GDR, hammer and compass", &[BLACK, RED, GOLD], false, true), f("shunter's yellow signal flag", &[GOLD], false, true)], stars: Some(SkyStyle::Wash) },
    Identity { id: 6, year: 1977, place: "La Joliette, Marseille", sky: "autumn day, overcast",
        paper: [0.92, 0.85, 0.70], ink: [0.16, 0.10, 0.06], accents: [[0.86, 0.45, 0.10], [0.55, 0.33, 0.15], [0.76, 0.66, 0.25]],
        tone: t(Ink::Brush, 10.0, 20.0), border: b(6.0, 0.0, 0.0, 0.0, Motif::Torn), letters: l(Face::Bangers, Cut::Shadow, 1.12, -12.0),
        voice: ["VL(A)M", "TAC-A-TAC", "TCH(O)F", "BRA(OU)M", "VL(A)NG", "DZ(OI)NG", "CL(A)C", "(OU)F"],
        radar: r("harbour plan with a coffee ring", Grid::Plan, 24, false), health: Segment::Rivet,
        props: [p("container", ["shut", "open, empty", "dented"]), p("fishing nets", ["heap", "hung to dry", "over a crate"]), n("dockers' coal stove", ["burning", "smoking", "cold"])],
        arms: ["p45", "r357", "sg12p", "br762"], man: m("leather jacket and flares", "counts banknotes, holds his hat", "cigarette glow"),
        flags: [f("City of Marseille, blue cross", &[WHITE], false, true), f("Panama ensign, four quarters", &[WHITE, RED, BLUE, WHITE], true, true)], stars: None },
    Identity { id: 7, year: 1985, place: "Costa Sombra", sky: "dawn, rain",
        paper: [0.87, 0.90, 0.76], ink: [0.04, 0.11, 0.06], accents: [[0.93, 0.33, 0.10], [0.98, 0.66, 0.60], [0.13, 0.46, 0.26]],
        tone: t(Ink::Brush, 13.0, 70.0), border: b(4.0, 0.0, 0.0, 18.0, Motif::Teeth), letters: l(Face::ShantellExtraBold, Cut::Drip, 1.05, -4.0),
        voice: ["P(U)M", "TRA-TRA", "CH(I)S", "B(U)M", "CR(A)S", "T(A)N", "CH(O)F", "(AY)"],
        radar: r("wet field map with contours", Grid::Contours, 12, false), health: Segment::Leaf,
        props: [p("stilt hut", ["thatch", "tin roof", "half fallen"]), p("fuel drum stack", ["upright", "lying", "leaking"]), n("carved face in a tree", ["old", "fresh", "with a helmet"])],
        arms: ["p45", "ar556", "ar762", "am50"], man: m("floppy hat, tiger stripes, rain cape", "empties the rain out of his cap", "startled birds"),
        flags: [f("Costa Sombra, white sun", &[[0.10, 0.45, 0.60], WHITE, GREEN], false, true), f("Frente Sombra banner", &[BLACK, GREEN, BLACK], true, true)], stars: None },
    Identity { id: 8, year: 1988, place: "Halcyon Tower, Los Angeles", sky: "winter night, clear",
        paper: [0.90, 0.90, 0.95], ink: [0.06, 0.04, 0.12], accents: [[1.00, 0.15, 0.60], [0.10, 0.95, 0.95], [0.60, 0.20, 1.00]],
        tone: t(Ink::Dots, 4.0, 45.0), border: b(1.5, 1.5, 2.0, 0.0, Motif::Slash), letters: l(Face::Bangers, Cut::Speed, 1.20, -18.0),
        voice: ["BL(A)M", "BUDDA", "PF(F)T", "KAB(OO)M", "KR(A)SH", "SP(A)NG", "KL(A)K", "(OO)F"],
        radar: r("pixel grid of a pager", Grid::Pixels, 0, true), health: Segment::Pixel,
        props: [p("office desk", ["tidy", "computer on", "overturned"]), p("Christmas tree", ["lit", "half lit", "fallen"]), n("office party paper trail", ["streamers", "burst balloons", "fax roll"])],
        arms: ["p9", "smg9c", "ar556", "br762"], man: m("shoulder harness, long hair, no hat", "looks at his watch, warms at the vent", "radio burst"),
        flags: [f("USA, stars and stripes", &[RED, WHITE, BLUE], false, false), f("California bear flag", &[WHITE, WHITE, RED], false, true)], stars: Some(SkyStyle::Dots) },
    Identity { id: 9, year: 1997, place: "Golden Harbour, Hong Kong", sky: "summer dusk, rain",
        paper: [0.93, 0.92, 0.88], ink: [0.05, 0.08, 0.09], accents: [[0.00, 0.60, 0.60], [1.00, 0.50, 0.10], [0.15, 0.25, 0.35]],
        tone: t(Ink::Dots, 11.0, 60.0), border: b(7.0, 0.0, 0.0, 0.0, Motif::Dash), letters: l(Face::PermanentMarker, Cut::Halo, 1.00, -14.0),
        voice: ["BAKY(U)N", "DODODO", "PUSH(U)", "DOK(A)N", "GASH(A)N", "K(I)N", "KATSU", "G(U)H"],
        radar: r("round window lattice", Grid::Lattice, 8, false), health: Segment::Lantern,
        props: [p("neon sign", ["lit", "buzzing", "dark"]), p("umbrella", ["open", "folded", "blown out"]), n("shop shutter", ["up", "half down", "painted over"])],
        arms: ["p9", "smg9c", "sg12p", "ar762"], man: m("black suit, sunglasses at dusk", "wipes the rain out of his eyes", "mirror flash"),
        flags: [f("Union flag", &[BLUE, RED, WHITE], false, false), f("Hong Kong, colonial blue ensign", &[BLUE], false, true)], stars: None },
    Identity { id: 10, year: 2010, place: "Tangier, Morocco", sky: "spring day, clear",
        paper: [0.99, 0.99, 0.98], ink: [0.08, 0.10, 0.22], accents: [[0.76, 0.30, 0.16], [0.95, 0.68, 0.14], [0.10, 0.36, 0.66]],
        tone: t(Ink::Engraving, 9.0, 45.0), border: b(2.0, 2.0, 9.0, 0.0, Motif::Tiles), letters: l(Face::SpecialElite, Cut::Worn, 1.00, 0.0),
        voice: ["t(a)k", "tr(a)t", "p(t)", "d(u)m.", "k(r)sh", "t(i)nk", "t(p)", "h(k)"],
        radar: r("eight-pointed star of a tiled floor", Grid::Star, 8, false), health: Segment::Tile,
        props: [p("satellite dish", ["clean", "rusted", "painted"]), p("laundry line", ["sheets", "carpets", "bare"]), n("roof cat", ["asleep", "arched", "running"])],
        arms: ["p9", "smg9c", "cb556", "sn338"], man: m("plate carrier and cap, or djellaba", "pours mint tea from high", "phone screen"),
        flags: [f("Morocco, green star", &[RED], false, true), f("port pilot flag, white and red", &[WHITE, RED], true, true)], stars: None },
    Identity { id: 11, year: 2014, place: "Terminus, Kerguelen", sky: "winter night, rain",
        paper: [0.88, 0.87, 0.85], ink: [0.10, 0.10, 0.10], accents: [[0.55, 0.38, 0.32], [0.45, 0.50, 0.55], [0.74, 0.70, 0.60]],
        tone: t(Ink::Wash, 18.0, 80.0), border: b(8.0, 1.0, 3.0, -16.0, Motif::Rivets), letters: l(Face::Anton, Cut::Frost, 1.15, 0.0),
        voice: ["KR(A)K", "BRT", "ff(t)", "WH(U)MM", "ts(k)", "T(A)NG", "k(r)ch", "n(n)gh"],
        radar: r("satellite orbits", Grid::Orbits, 60, true), health: Segment::Gauge,
        props: [p("whale rib", ["standing", "fallen", "chained"]), p("satellite dish on a plinth", ["turning", "iced", "toppled"]), n("warning beacon", ["amber, turning", "red, blinking", "dead"])],
        arms: ["p9", "sg12p", "cb556", "sn338"], man: m("hooded storm shell, orange collar", "lights up under NO SMOKING", "orange strobe"),
        flags: [f("Voss banner", &[[0.70, 0.08, 0.08]], false, false), f("TAAF, torn, tricolour in the corner", &[BLUE], false, true)], stars: Some(SkyStyle::Brush) },
    Identity { id: 12, year: 1965, place: "Shooting Range", sky: "day, clear",
        paper: [0.97, 0.93, 0.62], ink: [0.10, 0.10, 0.12], accents: [[0.70, 0.12, 0.42], [0.98, 0.95, 0.86], [0.22, 0.30, 0.42]],
        tone: t(Ink::Engraving, 12.0, 0.0), border: b(1.5, 0.0, 0.0, 0.0, Motif::Ticks), letters: l(Face::SpecialElite, Cut::Solid, 1.10, 0.0),
        voice: ["P(O)W", "DAKKA", "F(U)P", "BL(A)ST", "KR(U)MP", "D(O)NG", "SW(S)H", "(U)H"],
        radar: r("stopwatch face", Grid::Clock, 60, false), health: Segment::Cartridge,
        props: [p("steel plate target", ["up", "swinging", "down"]), p("ammunition box stack", ["full", "one open", "empty"]), n("ear defenders on a hook", ["one pair", "row of five", "dropped"])],
        arms: ["", "", "", ""], man: m("paper man with scoring rings", "tips over when hit", "hole"),
        flags: [f("red range flag", &[RED], false, false), f("wind ribbon at each lane", &[WHITE, RED, WHITE], false, true)], stars: None },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{sweep, HOSTILE};

    fn pairs() -> impl Iterator<Item = (&'static Identity, &'static Identity)> {
        ALL.iter().enumerate().flat_map(|(i, a)| ALL[i + 1..].iter().map(move |b| (a, b)))
    }
    fn game(file: &str) -> Option<String> { std::fs::read_to_string(format!("{}/../../crates/{file}", env!("CARGO_MANIFEST_DIR"))).ok() }

    #[test]
    fn any_two_levels_differ_for_every_eye_and_every_law() {
        // `sweep` never visits the default law, so it is measured here by itself.
        let mut worst = [(9.0f32, 0, 0, Eye::Normal); 5];
        for eye in Eye::ALL { for (a, b) in pairs() {
            let d = distance(a, b, eye, &StyleLaw::default());
            for (w, x) in worst.iter_mut().zip([d.colour, d.form, d.voice, d.world, d.total]) { if x < w.0 { *w = (x, a.id, b.id, eye) } }
        } }
        println!("STYLE nearest pairs: colour {:?} form {:?} voice {:?} world {:?} total {:?}", worst[0], worst[1], worst[2], worst[3], worst[4]);
        assert!(worst[0].0 >= 0.20 && worst[4].0 >= 0.65, "two levels look alike: {worst:?}");
        sweep::<StyleLaw>(|law, who| {
            for eye in Eye::ALL {
                for (a, b) in pairs() {
                    let (d, e) = (distance(a, b, eye, law), distance(b, a, eye, law));
                    assert_eq!(d, e, "{who}: symmetric");
                    let v = [d.colour, d.form, d.voice, d.world, d.total];
                    assert!(v.iter().all(|x| (0.0..=1.0).contains(x)), "{who}: {d:?}");
                    // Whatever the weights: no two levels share more than a few details.
                    assert!(d.form >= 0.65 && d.voice >= 0.85 && d.world >= 0.60, "{who} {eye:?} M{} M{}: {d:?}", a.id, b.id);
                }
                for d in &ALL { assert_eq!(distance(d, d, eye, law).total, 0.0, "M{} differs from itself", d.id); }
            }
        });
    }

    #[test]
    fn alert_and_health_read_for_every_eye_on_every_level() {
        let (mut full, mut hp, mut gap, mut apart) = (99.0f32, 99.0f32, 9.0f32, 9.0f32);
        for eye in Eye::ALL {
            for d in &ALL {
                for c in ALERT { full = full.min(contrast(seen(c, eye), seen(d.ink, eye))); }
                hp = hp.min(contrast(seen(HEALTH, eye), seen(d.paper, eye)));
            }
            for (i, c) in ALERT.iter().enumerate() {
                for o in &ALERT[..i] { gap = gap.min(delta_e(seen(*c, eye), seen(*o, eye))); }
                apart = apart.min(delta_e(seen(*c, eye), seen(HEALTH, eye)));
            }
        }
        println!("STYLE rings: alert on ink track {full:.2}, health on paper {hp:.2}, closest alert pair {gap:.3}, health to alert {apart:.3}");
        assert!(full >= 3.0 && hp >= 3.0, "filled and empty look alike: {full} {hp}");
        assert!(gap >= 0.13 && apart >= 0.10, "two meanings look alike: {gap} {apart}");
        let teeth = [1, 2, 3, 4].map(|i| crate::radar::teeth(crate::alert::Level::ALL[i]));
        assert!(teeth.windows(2).all(|w| w[0] < w[1]), "a shape doubles the colour: {teeth:?}");
        // The two palettes that are mine keep away from the alert colours; shipped ones (3, 5, 6, 9) come within 0.05.
        for d in [&ALL[0], &ALL[12]] { for a in d.accents { for c in ALERT { assert!(delta_e(a, c) >= 0.05, "M{}: accent {a:?} looks like alert {c:?}", d.id); } } }
    }

    #[test]
    fn accent_text_can_be_read() {
        sweep::<StyleLaw>(|law, who| for d in &ALL {
            assert!(contrast(d.ink, d.paper) >= 7.0, "M{} ink", d.id);
            for c in d.accents {
                let t = legible(c, d.paper, law);
                assert!(contrast(t, d.paper) >= law.text_contrast - 0.02, "{who} M{}: {:.2}", d.id, contrast(t, d.paper));
                assert_eq!(word_fill(d, c, 0.0, law), t, "a small word is plain and legible");
            }
        });
        println!("STYLE hot accent under 3:1 as raw text: {:?}", ALL.iter().filter(|d| contrast(d.accents[0], d.paper) < 3.0).map(|d| d.id).collect::<Vec<_>>());
        for x in HOSTILE { for y in [[x; 3], [0.0, x, 1.0]] { let t = legible(y, [x, 0.5, x], &StyleLaw::default()); assert!(t.iter().chain(&seen(y, Eye::Deutan)).chain(&[delta_e(y, t), contrast(y, t)]).all(|v| v.is_finite()));
        } }
    }

    #[test]
    fn decoration_never_looks_like_information() {
        sweep::<StyleLaw>(|law, who| for d in &ALL { for eye in Eye::ALL {
            let (fg, bg) = if d.radar.negative { (d.paper, d.ink) } else { (d.ink, d.paper) };
            let [f, g, b] = [fg, grid_colour(d, law), bg].map(|c| seen(c, eye));
            assert!(contrast(g, b) * 2.0 <= contrast(f, b) && delta_e(g, b) >= 0.02, "{who} M{}: grid {:.2}, ink {:.2}", d.id, contrast(g, b), contrast(f, b));
            assert_eq!(cut_at(&d.letters, law.cut_min_px - 1.0, law), Cut::Solid);
        } });
    }

    /// Tags of the two props per level that I call shipped, looked up in the live map source.
    #[test]
    fn shipped_props_are_in_the_maps() {
        const TAGS: [(&str, [&str; 2]); 13] = [("l00_proving", ["quonset hut", "target silhouette"]), ("l01_castle", ["cable", "set pine trunk"]), ("l02_villa", ["parasol", "urn"]),
            ("l03_base", ["radar dish", "console"]), ("l04_yacht", ["bollard", "deck chair"]), ("l05_railyard", ["wagon floor", "sodium lamp"]), ("l06_docks", ["container", "nets"]),
            ("l07_jungle", ["stilt", "drum stack"]), ("l08_tower", ["desk", "xmas tree"]), ("l09_mall", ["neon", "umbrella"]), ("l10_medina", ["DISH", "laundry pole"]),
            ("l11_lair", ["whale rib", "big dish landmark"]), ("l12_range", ["target stand", "ammo box stack"])];
        for (file, tags) in TAGS {
            let Some(src) = game(&format!("co_world/src/maps/{file}.rs")) else { return println!("STYLE props: SKIPPED") }; for t in tags { assert!(src.to_lowercase().contains(&t.to_lowercase()), "{file} has no {t}"); }
        }
        println!("STYLE props: 26 shipped tags found");
    }

    #[test]
    fn rows_are_complete_and_can_be_lettered() {
        const ATLAS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!?.,-'()";
        for (i, d) in ALL.iter().enumerate() { assert_eq!((d.id as usize, identity(d.id).map(|x| x.year)), (i, Some(d.year)));
            for w in d.voice {
                assert!(!w.is_empty() && w.len() <= 11 && w.chars().all(|c| ATLAS.contains(c)), "M{i}: {w} is not in the letter atlas");
                assert!(w.matches('(').count() <= 1 && w.matches('(').count() == w.matches(')').count(), "M{i}: {w}");
            }
            assert_eq!(d.props.iter().filter(|p| p.new).count(), 1, "M{i}: two shipped props and one new");
            assert!(d.props.iter().all(|p| p.kinds[0] != p.kinds[1] && p.kinds[1] != p.kinds[2] && p.kinds[0] != p.kinds[2]));
            assert!((0.8..=1.3).contains(&d.letters.wide) && d.letters.slant_deg.abs() <= 20.0 && (3.0..=20.0).contains(&d.tone.px));
        }
        assert!(identity(13).is_none());
        for d in &ALL { // GROUND owns which national flag flies; my row must show the same one
            let land = crate::ground::flag_of(d.id).0.split(',').next().unwrap(); assert!(d.flags.iter().any(|f| f.what.starts_with(land)), "M{}: GROUND flies {land}", d.id);
        }
        // What must be unique, is: one look at the disc, the arc or the border names the level.
        for (a, b) in pairs() {
            assert!(a.radar.grid != b.radar.grid && a.health != b.health && a.border.motif != b.border.motif && a.man.mark != b.man.mark && a.ground() != b.ground());
            assert!((a.letters.face, a.letters.cut) != (b.letters.face, b.letters.cut), "M{} M{} share letters", a.id, b.id);
        }
    }

    /// Reads the live game source (read only): every weapon exists and is not younger than its level. Skipped outside the repo.
    #[test]
    fn weapons_exist_in_their_year() {
        let Some(src) = game("co_combat/src/weapons.rs") else { return println!("STYLE weapons: SKIPPED, no game source") };
        let mut n = 0; for d in &ALL {
            for w in d.arms.iter().filter(|w| !w.is_empty()) {
                let line = src.lines().find(|x| x.contains(&format!("(\"{w}\", \""))).unwrap_or_else(|| panic!("{w} is not in the catalogue"));
                let year: u32 = line.split(|c: char| !c.is_ascii_digit()).filter(|x| x.len() == 4).filter_map(|x| x.parse().ok()).find(|y| (1900..2100).contains(y)).unwrap();
                assert!(year <= d.year, "M{} {}: {w} is from {year}", d.id, d.year);
                n += 1;
            }
        }
        println!("STYLE weapons: {n} entries checked");
    }
}
