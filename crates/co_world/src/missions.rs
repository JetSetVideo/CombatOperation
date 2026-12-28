//! MISSIONS lane (Historian + Cinematographer). The ten `MissionDef`s, exactly
//! per `def::CANON` (ids, years, places, seasons, times, weather, films).
//!
//! * One fictional agent per era, matricule `CO-<year>-<2 digits>-<letter>`.
//! * Briefings: 4 typewriter paragraphs each, period context + BD flavour.
//!   Every organisation and named antagonist below is FICTIONAL; real history
//!   appears only as public background (treaties, events, places).
//! * Objective TEXT/KIND/SCORE live here (`objective_specs`), positions live in
//!   MAPS' `LevelDef::objectives` (matched by id). `apply_specs` merges them.
//! * Loadout names must match the COMBAT catalogue (`plugins/combat.rs`).
use crate::def::{EntranceDef, LevelDef, MissionDef, ObjectiveDef, ObjectiveKind, CANON};
use glam::Vec3;

/// COMBAT catalogue ids (`co_combat::weapons::catalogue()`, COMBAT-2 on the board),
/// with COMBAT's `era_from` (first year it fits). Mirror of `co_combat::weapons`; the
/// client re-checks every id through `co_combat::weapons::by_name` at mission start.
pub const CATALOGUE: [(&str, u32); 22] = [
    ("p22s", 1950), ("p765", 1950), ("p9", 1950), ("p45", 1950), ("r357", 1955), ("r357s", 1960),
    ("smg9s", 1950), ("smg45", 1950), ("smg9c", 1965), ("br762", 1950), ("ar762", 1955), ("ar556", 1965),
    ("cb556", 1995), ("sg12p", 1950), ("sg12d", 1950), ("sn762", 1955), ("sn338", 1990), ("am50", 1985),
    ("xbow", 1950), ("frag", 1950), ("flash", 1977), ("smoke", 1950),
];
/// Slots 1..=5 in this order (COMBAT's client takes the loadout if all 5 resolve).
pub const LOADOUT_SLOTS: usize = 5;

pub fn weapon_min_year(id: &str) -> Option<u32> {
    CATALOGUE.iter().find(|(w, _)| *w == id).map(|(_, y)| *y)
}

/// Text side of one objective. MAPS places it (pos, radius) under the same id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectiveSpec {
    pub id: u32,
    pub kind: ObjectiveKind,
    pub label: &'static str,
    pub optional: bool,
    pub score: u32,
}

const fn spec(id: u32, kind: ObjectiveKind, label: &'static str, optional: bool, score: u32) -> ObjectiveSpec {
    ObjectiveSpec { id, kind, label, optional, score }
}

/// Mission 0 (Proving Ground training range, not in CANON): ids 1..=3 as MAPS placed them.
pub const PROVING_GROUND: [ObjectiveSpec; 3] = [
    spec(1, ObjectiveKind::Reach, "Reach the firing platform", false, 400),
    spec(2, ObjectiveKind::Retrieve, "Get the range log (brick house)", false, 800),
    spec(3, ObjectiveKind::Eliminate, "Tag the tower sniper (dummy rounds)", true, 400),
];

/// Narrative data that is not in CANON.
struct Story {
    codename: &'static str,
    title: &'static str,
    agent: &'static str,
    matricule: &'static str,
    loadout: &'static [&'static str],
    par_time_s: f32,
    briefing: [&'static str; 4],
    objectives: &'static [ObjectiveSpec],
}

use ObjectiveKind::*;

const STORIES_A: [Story; 5] = [
    // ---------------------------------------------------------------- 1 · 1954
    Story {
        codename: "EDELWEISS",
        title: "Where the Ravens Nest",
        agent: "Hugo Valcourt",
        matricule: "CO-1954-07-K",
        loadout: &["p22s", "smg9s", "br762", "sg12d", "frag"],
        par_time_s: 300.0,
        briefing: [
            "SALZBURG LAND, AMERICAN ZONE, JANUARY 1954. Nine winters after the war, Austria is still a house with four \
             landlords: Americans, British, French and Soviets share the country and nobody trusts the stairwell. \
             Up the Salzach valley above Werfen, the fortress SCHLOSS KRAEHENFELS sits on its rock like a crow on a fence post.",
            "Our source SNOWDROP, a cipher clerk with cold feet and a warm conscience, has photographed the order book of \
             THE GREY HAND, a ring of former officers who sell Western radar drawings to whoever pays in gold. The microfilm \
             is hidden in the archive tower. SNOWDROP is gone; the film is not.",
            "You go in the way nobody expects: on the roof of the goods cable car, in the snow, at night. The quartermaster, \
             OBERST KRAEHE, keeps the castle bells wired to an alarm. If they ring, every rifle on the mountain wakes up. \
             Quiet is cheaper than brave.",
            "Exfiltration: a requisitioned motorcycle waits behind the lower gatehouse. Ride it down to the valley road. \
             The Directorate does not know you, never met you, and will be very glad to see you on Monday. -- Desk K, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Ride the cable car up", false, 500),
            spec(2, Retrieve, "Grab the microfilm (archive tower)", false, 1000),
            spec(3, Eliminate, "Take out Oberst Kraehe", true, 600),
            spec(4, StayUndetected, "Keep the bells silent: no alarm", true, 500),
        ],
    },
    // ---------------------------------------------------------------- 2 · 1959
    Story {
        codename: "OPALE",
        title: "A Thief on the Corniche",
        agent: "Celeste Marchand",
        matricule: "CO-1959-03-C",
        loadout: &["p22s", "p765", "smg9s", "sg12d", "smoke"],
        par_time_s: 240.0,
        briefing: [
            "COTE D'AZUR, AUGUST 1959. The Fifth Republic is one summer old, the Riviera is full of film people, \
             princes of nothing and men who never say what they do. Cap Ferrat glows pink at dusk; the villas behind \
             the pines are lit like jewel boxes.",
            "VILLA LES MOUETTES belongs to the fence known as MONSIEUR OPALE, banker of LE SYNDICAT OPALE. Tonight he \
             hosts a garden party. Around the neck of his companion hangs the OPAL NECKLACE; inside its clasp sits a \
             microdot of allied naval call-signs, waiting for a buyer who arrives at midnight.",
            "Your cover: a guest who left early. Your route: the roofs, the terraces, the bougainvillea. A cat burglar \
             has been working this coast for a month and the police suspect everybody; if you are seen, you are the cat. \
             Photograph the guest ledger in the study if you can: we want to know who else was invited.",
            "A motor launch idles in the cove below the cliff path. Be aboard before the fireworks end. Remember: on this \
             coast a man in the wrong place is a suspect, a woman in the right dress is a guest. -- Desk C, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Climb to the flower terrace", false, 400),
            spec(2, Retrieve, "Steal the Opal necklace", false, 1000),
            spec(3, Retrieve, "Snap the guest ledger (study)", true, 400),
            spec(4, StayUndetected, "Leave no trace: no alarm", true, 600),
        ],
    },
    // ---------------------------------------------------------------- 3 · 1963
    Story {
        codename: "OBSIDIAN",
        title: "The Beam over Kingfisher Cay",
        agent: "Nathaniel Crane",
        matricule: "CO-1963-11-J",
        loadout: &["p9", "p22s", "smg9s", "sg12p", "frag"],
        par_time_s: 300.0,
        briefing: [
            "CARIBBEAN, APRIL 1963. Jamaica has been independent for eight months; the missile crisis of last October \
             still makes every radar operator in the region jumpy. Test rockets launched from the Florida coast have been \
             losing their telemetry over the sea, one after another, always at the same bearing.",
            "The bearing crosses KINGFISHER CAY, a guano island bought by THE OBSIDIAN FOUNDATION, a mining concern with \
             spotless paperwork and no visible mine. Fishermen speak of a dragon that breathes fire on the swamp at night. \
             Our analysts speak of a beam transmitter hidden under the volcano cone.",
            "Land on the north beach at sunrise, follow the mangrove path, and put the transmitter out of business with \
             the charges in your kit. The telemetry reels in the control room would tell us who reads the stolen signals. \
             A marine surveyor, last seen sampling the reef, may be held in the decontamination block.",
            "A seaplane will touch down at the jetty when the smoke rises. The Foundation's guards wear white overalls and \
             carry real rifles; the dragon, we are told, is a painted swamp buggy. Do not test that theory. -- Desk J, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Reach the mangrove path", false, 400),
            spec(2, Sabotage, "Plant charges on the transmitter", false, 1000),
            spec(3, Retrieve, "Take the reels (control room)", true, 500),
            spec(4, Rescue, "Free the surveyor (decon block)", true, 600),
        ],
    },
    // ---------------------------------------------------------------- 4 · 1968
    Story {
        codename: "CALYPSO",
        title: "Night Tide at Port Hercule",
        agent: "Vittoria Lanza",
        matricule: "CO-1968-05-V",
        loadout: &["p22s", "p765", "smg9c", "xbow", "smoke"],
        par_time_s: 240.0,
        briefing: [
            "MONACO, JULY 1968. Paris has barely cooled after May, Prague is holding its breath, and in Monte-Carlo the \
             season goes on as if history were a rumour. In Port Hercule the motor yacht CALYPSO NERA, sixty metres of \
             teak and chrome, throws a party every night and never seems to leave the quay.",
            "Her owner, the financier LUCIEN VARGA, plays chess against himself and wins. He is bored, and boredom is \
             expensive: we believe he financed the theft of two warhead ARMING UNITS from an allied depot, purely to see \
             if it could be done. The units are already gone. The ledger that says where is still in his stateroom safe.",
            "You know yachts, safes and rich men. Come aboard from the pontoon in the dark, keep to the rail shadows and \
             the engine deck, crack the safe, and leave the party exactly as you found it. Varga's bodyguard chief, \
             a gentleman the crew calls LE REQUIN, does not sleep and does not swim. Plan accordingly.",
            "Exfiltration by speedboat off the stern, harbour mouth, lights off. If the champagne stops flowing, the \
             whole harbour will know. Checkmate is a quiet word. -- Desk V, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Board the yacht from the pontoon", false, 400),
            spec(2, Retrieve, "Crack the stateroom safe", false, 1000),
            spec(3, Eliminate, "Take out Le Requin", true, 500),
            spec(4, StayUndetected, "Keep the party going: no alarm", true, 600),
        ],
    },
    // ---------------------------------------------------------------- 5 · 1972
    Story {
        codename: "KESTREL",
        title: "Wagon Seven",
        agent: "Konrad Feld",
        matricule: "CO-1972-09-B",
        loadout: &["p22s", "p9", "smg9s", "sn762", "smoke"],
        par_time_s: 300.0,
        briefing: [
            "EAST BERLIN, NOVEMBER 1972. The two German states are weeks from signing their Basic Treaty; transit trains \
             run on time and everybody smiles for the cameras. Underneath, the freight yards along the Spree are as grey \
             and patient as ever. Fog every night this week. Good.",
            "PROFESSOR KESTREL, a metallurgist with a conscience and a bad heart, has asked to come over. Our friends in \
             the yard have nailed him into a crate stencilled MACHINE PARTS and coupled it to WAGON SEVEN of a westbound \
             goods train. His papers travel separately, sealed in the same wagon.",
            "SECTION GREY of the railway security police knows a crate is leaving. They do not know which one, yet. \
             Reach the signal box, open wagon seven, take the papers and get the professor out of his box before the \
             dogs reach the platform. Trust nobody who offers you a cigarette.",
            "Out route: the old storm drain under the sector line, east end of the yard. Bring him through alive; a \
             dead professor is a funeral we cannot afford. Come in from the cold, Konrad. -- Desk B, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Reach the signal box", false, 500),
            spec(2, Retrieve, "Take the papers from wagon 7", false, 800),
            spec(3, Rescue, "Free KESTREL from his crate", false, 1000),
            spec(4, StayUndetected, "Stay unseen in the fog: no alarm", true, 600),
        ],
    },
];

const STORIES_B: [Story; 5] = [
    // ---------------------------------------------------------------- 6 · 1977
    Story {
        codename: "MISTRAL",
        title: "The Aluminium Case",
        agent: "Antoine Mercadier",
        matricule: "CO-1977-02-M",
        loadout: &["p45", "r357", "sg12p", "br762", "smoke"],
        par_time_s: 270.0,
        briefing: [
            "MARSEILLE, OCTOBER 1977. The mistral has blown for three days and the old port smells of diesel and sea \
             salt. The great smuggling networks of the early seventies were broken up on these quays; what grew back in \
             their place is smaller, quicker and better armed. Containers are changing the docks. So are the men.",
            "Somewhere in WAREHOUSE 14 sits an ALUMINIUM CASE. Four crews know it exists, three are willing to kill for it, \
             and nobody agrees on what is inside. We do: the master negatives of a forged bond issue printed for \
             THE CARLOTTI SYNDICATE, enough to drown a small bank. A Panamanian freighter loads it at noon.",
            "Get inside, take the case before the buyers do, and if you can, stop the broker they call LE CHIMISTE from \
             walking up that gangway. The gantry crane is the freighter's only way to load; a jammed crane buys us a day. \
             Grey sky, flat light, no shadows to hide in: move like a docker, not like a soldier.",
            "Your car waits at gate 3, engine warm, keys in the visor. Do not open the case. Everyone who opened it is \
             now a chalk outline in a report we wrote. -- Desk M, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Get into warehouse 14", false, 400),
            spec(2, Retrieve, "Seize the aluminium case", false, 1000),
            spec(3, Eliminate, "Stop Le Chimiste", true, 600),
            spec(4, Sabotage, "Jam the gantry crane", true, 400),
        ],
    },
    // ---------------------------------------------------------------- 7 · 1985
    Story {
        codename: "TOUCAN",
        title: "Rain at First Light",
        agent: "Ray Calderon",
        matricule: "CO-1985-14-R",
        loadout: &["p45", "ar556", "sg12p", "am50", "frag"],
        par_time_s: 330.0,
        briefing: [
            "REPUBLIC OF COSTA SOMBRA, JUNE 1985. The rainy season has started early. In the hills above the river, a deposed \
             colonel named TEODORO CRUZ LAZO and his mercenaries of the FRENTE SOMBRA have dug into an old coffee \
             plantation, waiting for enough money and enough rifles to take back a capital that does not want him.",
            "Four days ago they took DR. ELENA RUIZ, the engineer who runs the hydro dam downstream, to force the \
             government's hand. She is held in a hut at the centre of the compound. A gunship parked on the old \
             drying floor makes any rescue by air a short story. Its fuel lives in a depot of drums and sandbags.",
            "You go in on foot at dawn, in the rain, across the rope bridge. Blow the fuel depot, free the doctor, and if \
             the colonel steps into your sights, the republic will not send flowers. The guards are nervous: two of their \
             patrols vanished in the trees last week, and the men swear something up there is watching them.",
            "Extraction: a helicopter at the landing zone on the ridge, ten minutes after the depot goes up. It will not \
             wait for eleven. Bring the doctor, bring yourself, leave the jungle where it is. -- Desk R, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Cross the rope bridge", false, 400),
            spec(2, Sabotage, "Blow the fuel depot", false, 800),
            spec(3, Rescue, "Free Dr. Ruiz (centre hut)", false, 1000),
            spec(4, Retrieve, "Grab the radio codebook", true, 400),
            spec(5, Eliminate, "Take out Colonel Cruz Lazo", true, 600),
        ],
    },
    // ---------------------------------------------------------------- 8 · 1988
    Story {
        codename: "TINSEL",
        title: "Silent Night, Halcyon Tower",
        agent: "Dana Whitlock",
        matricule: "CO-1988-24-W",
        loadout: &["p9", "smg9c", "sg12p", "ar556", "flash"],
        par_time_s: 300.0,
        briefing: [
            "LOS ANGELES, DECEMBER 24, 1988. Downtown has grown a forest of glass towers this decade, paid for with \
             foreign money and Californian optimism. HALCYON TOWER is the newest: thirty-four floors, half of them still \
             empty, a vault on the thirtieth and an office Christmas party on the thirty-second.",
            "At 21:10 a professional crew led by ANTON KESSEL took the building. They call themselves a liberation front \
             on the phone to the police. They are not. They are thieves, and very good ones: the bearer bonds in the vault \
             are worth more than the tower, and the time lock opens itself if the override relay stays powered.",
            "You were at the party, off duty, with your service pistol and no shoes. The crew does not know you exist. \
             Reach the service stairs, cut the vault override relay, and if you can, free the hostages and take Kessel \
             down. His crew work like a clock: they walk out in thirty seconds if they feel the heat around the corner.",
            "The roof helipad is your way out; the police helicopter will lift whoever stands on it. Merry Christmas, \
             agent. Try to keep the windows in the frames. -- Desk W, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Reach the service stairs", false, 400),
            spec(2, Sabotage, "Cut the vault override relay", false, 1000),
            spec(3, Rescue, "Free the hostages (party floor)", true, 600),
            spec(4, Eliminate, "Take down Anton Kessel", true, 800),
        ],
    },
    // ---------------------------------------------------------------- 9 · 1997
    Story {
        codename: "LANTERN",
        title: "Rain on the Glass Atrium",
        agent: "Kit Lau Wing-kei",
        matricule: "CO-1997-06-H",
        // Jury V2 (historian): a seconded 1997 RHKP officer carries a revolver, not a .45 service pistol.
        loadout: &["p9", "r357s", "smg9c", "sg12p", "flash"],
        par_time_s: 270.0,
        briefing: [
            "KOWLOON, JUNE 30, 1997. Tomorrow at midnight the flag changes over Hong Kong. Typhoon rain lashes the harbour, \
             the markets are nervous, and every syndicate in the territory is moving money and paper before the new rules \
             arrive. Nobody is looking at a shopping centre at dusk. That is the point.",
            "GOLDEN HARBOUR PLAZA, five floors of glass, escalators and neon, is the laundry of THE JADE LANTERN, a \
             tidy crown of shell companies and debt collectors. In the security office sits a LEDGER DISK with every \
             account they own. Their lieutenant 'MIRROR' CHEUNG carries the only other copy in his head.",
            "You were seconded from the police for this; you know the plaza from your patrol days. Get to the atrium \
             teahouse, take the disk from the security office, and get the shop staff out before the shooting starts, \
             because it will. Cheung likes stand-offs, mirrors and doves. Do not stand still in front of glass.",
            "Exit: the ground-floor service door below the atrium light pole. If the escalators are blocked, the pole is a \
             very fast staircase. Tomorrow is a new era. Tonight is ours. -- Desk H, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Reach the atrium teahouse", false, 400),
            spec(2, Retrieve, "Take the disk (security office)", false, 1000),
            spec(3, Eliminate, "Take out 'Mirror' Cheung", true, 600),
            spec(4, Rescue, "Get the shop staff out", true, 400),
        ],
    },
    // ---------------------------------------------------------------- 10 · 2010
    Story {
        codename: "SIROCCO",
        title: "Rooftops of the White City",
        agent: "Nour Benali",
        matricule: "CO-2010-01-T",
        loadout: &["p22s", "p9", "cb556", "sn338", "flash"],
        par_time_s: 240.0,
        briefing: [
            "TANGIER, APRIL 2010. The new container port east of the city has made the strait busier than ever; the old \
             medina still climbs the hill in white terraces, satellite dishes, laundry lines and blue doors. Phones, \
             cameras and databases are everywhere now. Old trade, new tools.",
            "A freelance journalist, THEO MARLOWE, has a hard drive that proves our own Directorate once ran a deniable \
             contractor programme called PROJECT NOCTUA. NOCTUA was closed. Its last contractor, a man known only as \
             HOLLIS, did not get the memo. He is in the medina, and he has orders to clean up.",
            "Get onto the rooftops above the cafe, recover the drive before HOLLIS does, and keep the journalist breathing. \
             The streets below are a maze; the roofs are a straight line if you can jump. Local police are already \
             looking for a running foreigner; do not give them a reason to look at you.",
            "Exit through the port gate, ferry ticket in your jacket. This one is personal for the Directorate, Nour. \
             It is also the last page of a long file. Close it cleanly. -- Desk T, C.O.D.",
        ],
        objectives: &[
            spec(1, Reach, "Get onto the cafe rooftops", false, 400),
            spec(2, Retrieve, "Recover Marlowe's hard drive", false, 1000),
            spec(3, Eliminate, "Stop the contractor Hollis", true, 600),
            spec(4, StayUndetected, "Stay off police radar: no alarm", true, 600),
        ],
    },
];

// ---------------------------------------------------------------- 11 · 2014 (wave 5 finale, CORE seed;
// TACTICS4 owns objectives/AI, SETS5 places them in l11_lair.rs)
const STORY_FINALE: Story = Story {
    codename: "TERMINUS",
    title: "The Lair at the End of the World",
    agent: "Idris Valcourt",
    matricule: "CO-2014-11-Z",
    loadout: &["p9", "cb556", "sg12p", "sn338", "frag"],
    par_time_s: 360.0,
    briefing: [
        "KERGUELEN ISLANDS, SOUTHERN OCEAN, JULY 2014. Three thousand kilometres from anywhere, a whaling station \
         abandoned in the sixties has grown a satellite farm, a desalination plant and a private airstrip. The weather \
         station staff were replaced in March by men who do not read thermometers.",
        "Every file we closed since 1954 had a loose thread: the Grey Hand's gold, the Obsidian beam, Varga's arming \
         units, the NOCTUA contractors. Pull them together and they end here, at TERMINUS, the private island of the \
         industrialist ALARIC VOSS, who has spent sixty years and four fortunes buying other people's secrets.",
        "Voss's masterpiece guards the lair: GOLIATH, a two-legged war machine with armour plates, twin weapon arms and \
         no conscience to appeal to. Plates come off; so do arms, and an arm that is gone no longer shoots. Get into \
         the silo control room, wipe the archive core, and if you can, put Voss and his machine out of business.",
        "Extraction by submarine at the old whaling slip, high tide, no lights. Your grandfather opened this file in a \
         castle in the snow. Close it, Idris. Then come home and tell nobody. -- Desk Z, C.O.D.",
    ],
    objectives: &[
        spec(1, Reach, "Get into the whaling station", false, 400),
        spec(2, Sabotage, "Wipe the archive core (silo)", false, 1000),
        spec(3, Eliminate, "Destroy GOLIATH", true, 1000),
        spec(4, StayUndetected, "Reach the silo unseen: no alarm", true, 500),
    ],
};

fn story(id: u32) -> Option<&'static Story> {
    match id {
        1..=5 => STORIES_A.get(id as usize - 1),
        6..=10 => STORIES_B.get(id as usize - 6),
        11 => Some(&STORY_FINALE),
        _ => None,
    }
}

/// Split CANON's "Film A; Film B" into a list.
fn films(s: &str) -> Vec<String> {
    s.split(';').map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect()
}

/// The campaign missions (1..=11), in id order, built from `CANON` + the story table.
pub fn missions() -> Vec<MissionDef> {
    CANON.iter().filter_map(|c| mission(c.0)).collect()
}

/// One mission by id (1..=11).
pub fn mission(id: u32) -> Option<MissionDef> {
    let c = CANON.iter().find(|c| c.0 == id)?;
    let s = story(id)?;
    let (id, year, location, city, country, season, time_of_day, weather, film) = *c;
    Some(MissionDef {
        id,
        codename: s.codename.to_string(),
        title: s.title.to_string(),
        year,
        city: city.to_string(),
        country: country.to_string(),
        location: location.to_string(),
        season,
        time_of_day,
        weather,
        agent_name: s.agent.to_string(),
        agent_matricule: s.matricule.to_string(),
        briefing: s.briefing.iter().map(|p| p.to_string()).collect(),
        film_inspirations: films(film),
        loadout: s.loadout.iter().map(|w| w.to_string()).collect(),
        par_time_s: s.par_time_s,
    })
}

/// Objective text/kind/score for a mission. Ids follow MAPS' scheme
/// `mission_id * 10 + k` (k = 1..=5, the order in the story table), e.g.
/// mission 3 -> 31, 32, 33, 34. Empty for unknown missions.
pub fn objective_specs(mission_id: u32) -> Vec<ObjectiveSpec> {
    if mission_id == 0 {
        return PROVING_GROUND.to_vec();
    }
    story(mission_id)
        .map(|s| s.objectives.iter().map(|o| ObjectiveSpec { id: mission_id * 10 + o.id, ..*o }).collect())
        .unwrap_or_default()
}

/// One spec by its full id (`mission_id * 10 + k`).
pub fn objective_spec(mission_id: u32, objective_id: u32) -> Option<ObjectiveSpec> {
    objective_specs(mission_id).into_iter().find(|o| o.id == objective_id)
}

/// Merge MISSIONS text into MAPS' placed objectives: matching ids take this
/// lane's kind/label/optional/score (MAPS keeps pos/radius). Spec objectives
/// MAPS did not place are appended with `pos = end_zone centre`, radius 0
/// (Reach/Retrieve/Sabotage/Rescue without a placement complete at the end zone;
/// StayUndetected/Eliminate never need a position).
pub fn apply_specs(level: &mut LevelDef) {
    let specs = objective_specs(level.mission_id);
    for o in level.objectives.iter_mut() {
        if let Some(s) = specs.iter().find(|s| s.id == o.id) {
            o.kind = s.kind;
            o.label = s.label.to_string();
            o.optional = s.optional;
            o.score = s.score;
        }
    }
    let end = level.end_zone.center();
    for s in &specs {
        if !level.objectives.iter().any(|o| o.id == s.id) {
            level.objectives.push(ObjectiveDef { id: s.id, kind: s.kind, pos: end, radius: 0.0, label: s.label.to_string(), optional: s.optional, score: s.score });
        }
    }
    level.objectives.sort_by_key(|o| o.id);
}

/// Placed objective defs for a mission without a `LevelDef` (pos = `fallback`).
pub fn objective_defs(mission_id: u32, fallback: Vec3) -> Vec<ObjectiveDef> {
    objective_specs(mission_id)
        .into_iter()
        .map(|s| ObjectiveDef { id: s.id, kind: s.kind, pos: fallback, radius: 0.0, label: s.label.to_string(), optional: s.optional, score: s.score })
        .collect()
}

/// R1 (wave 5): the shooting range's own training dossier (level 12, not a campaign mission: no objectives to
/// complete, no end zone; Esc / [M] returns to the menu). The drills are shown on the briefing instead of objectives.
pub const RANGE_DRILLS: [&str; 5] = [
    "Take any gun from the long table [F]",
    "Pop-up targets at 10 / 25 / 50 / 100 m",
    "Run the timer course: hit every plate",
    "Watch the barrel heat: let it cool",
    "Done? Esc or [M] back to the menu",
];

pub fn range_mission(year: u32) -> MissionDef {
    MissionDef {
        id: crate::def::RANGE_LEVEL_ID,
        codename: "LIVE FIRE".into(),
        title: "The Range at the Annex".into(),
        year,
        city: "Undisclosed".into(),
        country: "Training Annex".into(),
        location: "shooting range".into(),
        season: crate::def::Season::Summer,
        time_of_day: crate::def::TimeOfDay::Day,
        weather: crate::def::Weather::Clear,
        agent_name: "Field Agent".into(),
        agent_matricule: format!("CO-{year}-00-R"),
        briefing: vec![
            "TRAINING ANNEX, LIVE-FIRE RANGE. Every weapon the Directorate ever issued, from a 1950 Walther to a \
             2014 carbine, lies on the long table under the lamps. The armourer counts them out and counts them back in."
                .into(),
            "Lanes at ten, twenty-five, fifty and a hundred metres. Targets pop up and move; the board keeps your \
             score, your time and your hits per weapon. Barrels heat up and must cool down: the range teaches patience."
                .into(),
            "No dossier, no extraction, no clock you cannot stop. Shoot until you know each gun by its kick, then walk \
             back to the menu with Esc or [M]. -- Range Officer, C.O.D."
                .into(),
        ],
        film_inspirations: vec!["Every armoury scene ever filmed".into()],
        loadout: ["p9", "smg9c", "ar556", "sg12p", "frag"].iter().map(|w| w.to_string()).collect(),
        par_time_s: 0.0,
    }
}

/// Scripted enemy entrances (wave 5 D5, TACTICS4): used sparingly, one beat per mission where the story calls for
/// reinforcements. `yaw` = direction the squad moves out (forward (-sin, 0, -cos)); see `co_ai::entrance`.
/// Placements are checked against the level by `co_ai/tests/entrances.rs` (and again at runtime).
pub fn entrances(mission_id: u32) -> Vec<EntranceDef> {
    use crate::def::{EntranceCue as C, EntranceKind as K};
    let e = |id: u32, kind: K, pos: [f32; 3], yaw: f32, cue: C, roles: &[&str]| EntranceDef { id, kind, pos: Vec3::from_array(pos), yaw, cue, roles: roles.iter().map(|r| r.to_string()).collect() };
    use std::f32::consts::{FRAC_PI_2, PI};
    match mission_id {
        // 1954: the bells ring -> the guardhouse door is kicked open and the castle guard pours out.
        1 => vec![e(1, K::DoorBreach, [-18.0, 6.0, -46.15], PI, C::Alarm, &["guard", "guard", "heavy"])],
        // 1972: the papers leave wagon seven -> Section Grey's van brakes in the fog (the dog arrives with lane DOG, gate 6.5).
        5 => vec![e(1, K::Van, [27.0, 0.0, -32.0], PI, C::Objective(52), &["guard", "guard", "guard"])],
        // 1977: the case changes hands -> the Carlotti buyers arrive by van at the quay gate.
        6 => vec![e(1, K::Van, [-5.0, 0.0, 48.0], 0.0, C::Objective(62), &["guard", "heavy", "guard"])],
        // 1985: the depot goes up -> the colonel's reserve jumps from the circling Islander.
        7 => vec![e(1, K::Parachute, [22.0, 0.0, -28.0], 0.0, C::Objective(72), &["guard", "guard", "guard"])],
        // 1988: the override relay dies -> DING, Kessel's men come up in the service lift.
        8 => vec![e(1, K::Lift, [3.0, 10.8, -23.0], -FRAC_PI_2, C::Objective(82), &["guard", "heavy"])],
        // 2010: on the rooftops -> Hollis's team rappels off the minaret house onto the terrace ahead.
        10 => vec![e(1, K::Rappel, [-13.0, 7.0, 55.0], -FRAC_PI_2, C::Objective(101), &["guard", "guard"])],
        // 2014: SETS5 authors the lair's five set-piece entrances in l11_lair.rs (they win via `entrances_for`).
        _ => Vec::new(),
    }
}

/// The entrances a level runs: SETS5's own `LevelDef::entrances` when it authored any, else `entrances(id)`.
pub fn entrances_for(level: &LevelDef) -> Vec<EntranceDef> {
    if level.entrances.is_empty() { entrances(level.mission_id) } else { level.entrances.clone() }
}

/// `CO-<year>-<2 digits>-<letter>` with the mission year.
pub fn matricule_ok(m: &str, year: u32) -> bool {
    let parts: Vec<&str> = m.split('-').collect();
    parts.len() == 4
        && parts[0] == "CO"
        && parts[1] == year.to_string()
        && parts[2].len() == 2
        && parts[2].chars().all(|c| c.is_ascii_digit())
        && parts[3].len() == 1
        && parts[3].chars().all(|c| c.is_ascii_uppercase())
}

/// Human strings for the briefing header ("WINTER · NIGHT · SNOW").
pub fn conditions_line(m: &MissionDef) -> String {
    format!("{:?} · {:?} · {:?}", m.season, m.time_of_day, m.weather).to_uppercase()
}

/// Casting (Historian): is the mission agent a woman? Read by the client to set the player's
/// `NeedsRig.archetype` (Agent + sex). Missions 2 (Celeste Marchand), 4 (Vittoria Lanza),
/// 8 (Dana Whitlock), 9 (Kit Lau Wing-kei) and 10 (Nour Benali) field women agents; 0 (training
/// recruit) and unknown ids default to male.
pub fn agent_is_female(mission_id: u32) -> bool {
    matches!(mission_id, 2 | 4 | 8 | 9 | 10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::def::{Season, TimeOfDay, Weather};

    #[test]
    fn ten_missions_match_canon() {
        let ms = missions();
        assert_eq!(ms.len(), CANON.len(), "every CANON id has a story (wave 5: 11 with the finale)");
        for (m, c) in ms.iter().zip(CANON.iter()) {
            assert_eq!(m.id, c.0);
            assert_eq!(m.year, c.1);
            assert_eq!(m.location, c.2);
            assert_eq!(m.city, c.3);
            assert_eq!(m.country, c.4);
            assert_eq!(m.season, c.5);
            assert_eq!(m.time_of_day, c.6);
            assert_eq!(m.weather, c.7);
            assert_eq!(m.film_inspirations.join("; "), c.8);
        }
        assert_eq!(ms[0].season, Season::Winter);
        assert_eq!(ms[0].time_of_day, TimeOfDay::Night);
        assert_eq!(ms[0].weather, Weather::Snow);
    }

    #[test]
    fn years_run_1950s_to_2010_in_order() {
        let ys: Vec<u32> = missions().iter().map(|m| m.year).collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
        assert!((1950..1960).contains(&ys[0]));
        assert_eq!(ys[9], 2010, "mission 10 closes the 1954-2010 run");
        assert_eq!(*ys.last().unwrap(), 2014, "wave 5 finale (mission 11)");
    }

    #[test]
    fn matricules_follow_format_and_are_unique() {
        let ms = missions();
        for m in &ms {
            assert!(matricule_ok(&m.agent_matricule, m.year), "{} {}", m.id, m.agent_matricule);
            assert!(!m.agent_name.is_empty());
        }
        let mut all: Vec<&str> = ms.iter().map(|m| m.agent_matricule.as_str()).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), ms.len());
        assert!(matricule_ok("CO-1954-07-K", 1954));
        assert!(!matricule_ok("CO-1954-7-K", 1954));
        assert!(!matricule_ok("CO-1955-07-K", 1954));
        assert!(!matricule_ok("XX-1954-07-K", 1954));
        assert!(!matricule_ok("CO-1954-07-k", 1954));
        assert!(!matricule_ok("CO-1954-07-KK", 1954));
    }

    #[test]
    fn briefings_are_3_to_5_real_paragraphs() {
        for m in missions() {
            assert!((3..=5).contains(&m.briefing.len()), "mission {}", m.id);
            for p in &m.briefing {
                assert!(p.len() > 150, "short paragraph in {}: {p}", m.id);
                assert!(!p.contains("  "), "double space (bad line continuation) in {}: {p}", m.id);
                assert!(p.is_ascii(), "non-ascii glyph in {} (typewriter font coverage)", m.id);
            }
            // the period anchor: the year is named in the dossier
            assert!(m.briefing[0].contains(&m.year.to_string()), "mission {} lacks its year", m.id);
        }
    }

    #[test]
    fn loadouts_are_5_catalogue_ids_and_era_correct() {
        for m in missions() {
            assert_eq!(m.loadout.len(), LOADOUT_SLOTS, "mission {}", m.id);
            for w in &m.loadout {
                let y = weapon_min_year(w).unwrap_or_else(|| panic!("mission {} unknown weapon {w}", m.id));
                assert!(m.year >= y, "anachronism in mission {}: {w} needs {y}", m.id);
            }
            let mut d = m.loadout.clone();
            d.sort();
            d.dedup();
            assert_eq!(d.len(), LOADOUT_SLOTS, "duplicate weapon in mission {}", m.id);
        }
        assert_eq!(weapon_min_year("sn338"), Some(1990));
        assert_eq!(weapon_min_year("nope"), None);
    }

    #[test]
    fn objectives_have_required_core_and_scores() {
        for id in 1..=11 {
            let os = objective_specs(id);
            assert!((3..=6).contains(&os.len()), "mission {id}");
            assert!(os.iter().any(|o| !o.optional), "mission {id} needs a required objective");
            assert!(os.iter().any(|o| o.optional), "mission {id} needs an optional objective");
            for (i, o) in os.iter().enumerate() {
                assert_eq!(o.id, id * 10 + i as u32 + 1, "ids are mission*10 + k (MAPS scheme)");
                assert!(o.score >= 100 && o.score <= 1000);
                assert!(!o.label.is_empty());
            }
            assert!(objective_spec(id, id * 10 + 1).is_some());
            assert!(objective_spec(id, 1).is_none());
            assert!(objective_spec(id, 99).is_none());
        }
        assert_eq!(objective_specs(0).len(), 3, "proving ground specs");
        assert!(objective_specs(12).is_empty(), "12 = shooting range, no CANON story");
    }

    #[test]
    fn casting_is_balanced_and_named() {
        let fem: Vec<u32> = (1..=10).filter(|&i| agent_is_female(i)).collect();
        assert_eq!(fem, vec![2, 4, 8, 9, 10]);
        assert!(!agent_is_female(0) && !agent_is_female(11));
        // every cast agent exists in the campaign and has a name
        for id in fem {
            assert!(!mission(id).unwrap().agent_name.is_empty());
        }
    }

    #[test]
    fn par_times_are_sane() {
        for m in missions() {
            assert!(m.par_time_s >= 120.0 && m.par_time_s <= 600.0);
        }
    }

    #[test]
    fn apply_specs_merges_text_and_keeps_positions() {
        use co_core::{Aabb, MaterialId};
        let mut lvl = LevelDef {
            mission_id: 4,
            name: "t".into(),
            bounds: Aabb::new(Vec3::splat(-50.0), Vec3::splat(50.0)),
            ground: MaterialId::Concrete,
            ground_color: [0.5; 3],
            solids: vec![],
            props: vec![],
            interactives: vec![],
            lights: vec![],
            player_spawn: Vec3::ZERO,
            player_yaw: 0.0,
            bots: vec![],
            start_zone: Aabb::from_center_half(Vec3::ZERO, Vec3::ONE),
            end_zone: Aabb::from_center_half(Vec3::new(0.0, 1.0, -40.0), Vec3::ONE),
            objectives: vec![ObjectiveDef { id: 42, kind: Reach, pos: Vec3::new(3.0, 0.0, 4.0), radius: 2.0, label: "maps".into(), optional: true, score: 1 }],
            sun_dir: Vec3::NEG_Y,
            sun_lux: 1.0,
            sun_color: [1.0; 3],
            ambient: 0.1,
            ambient_color: [1.0; 3],
            fog_color: [1.0; 3],
            fog_start: 10.0,
            fog_end: 100.0,
            paper: [1.0; 3],
            ink: [0.0; 3],
            accents: [[1.0; 3]; 3],
            ambient_c: 18.0,
            altitude_hint: 0.0,
            ground_holes: vec![],
            height_patches: vec![],
            phys_props: vec![],
            entrances: vec![],
            scenes: Vec::new(),
                drum_ramps: Vec::new(),
                grown: Vec::new(),
        };
        apply_specs(&mut lvl);
        assert_eq!(lvl.objectives.len(), objective_specs(4).len());
        let o2 = &lvl.objectives[1];
        assert_eq!(o2.id, 42);
        assert_eq!(o2.pos, Vec3::new(3.0, 0.0, 4.0));
        assert_eq!(o2.radius, 2.0);
        assert_eq!(o2.kind, Retrieve);
        assert!(!o2.optional);
        assert_eq!(o2.score, 1000);
        // unplaced ones land on the end zone with radius 0
        assert_eq!(lvl.objectives[0].pos, Vec3::new(0.0, 1.0, -40.0));
        assert_eq!(lvl.objectives[0].radius, 0.0);
    }
}

#[cfg(test)]
mod t4_probe {
    /// TACTICS4 placement probe: `T4_PROBE=1 cargo test -p co_world t4_probe -- --nocapture --ignored`.
    #[test]
    #[ignore]
    fn t4_probe() {
        for id in 1..=12u32 {
            let Some(mut l) = crate::maps::level(id) else { continue };
            super::apply_specs(&mut l);
            println!("== L{id} {} bounds {:?}..{:?} spawn {:?} yaw {:.2} end {:?}..{:?} bots {}", l.name, l.bounds.min, l.bounds.max, l.player_spawn, l.player_yaw, l.end_zone.min, l.end_zone.max, l.bots.len());
            for o in &l.objectives {
                println!("  OBJ {} {:?} r{:.1} {:?} '{}'", o.id, o.kind, o.radius, o.pos, o.label);
            }
            for i in &l.interactives {
                if matches!(i.kind, crate::InteractiveKind::Door | crate::InteractiveKind::Vehicle | crate::InteractiveKind::Alarm) {
                    println!("  INT {} {:?} c{:?} s{:?}", i.id, i.kind, i.center, i.size);
                }
            }
            for s in &l.solids {
                let t = s.tag.to_ascii_lowercase();
                if t.contains("roof") || t.contains("lift") || t.contains("elevator") || t.contains("van") || t.contains("garage") || t.contains("road") {
                    println!("  SOL '{}' c{:?} s{:?}", s.tag, s.center, s.size);
                }
            }
            for e in &l.entrances {
                println!("  ENT {:?}", e);
            }
        }
    }
}

#[cfg(test)]
mod t4_tests {
    use super::*;

    /// A5: objective lines are short, actionable imperatives (HUD récitatif + briefing panel), every mission 0..=11.
    #[test]
    fn objective_labels_are_short_imperatives() {
        const VERBS: [&str; 22] = [
            "Reach", "Get", "Tag", "Ride", "Grab", "Take", "Keep", "Climb", "Steal", "Snap", "Leave", "Plant", "Free", "Board",
            "Crack", "Stay", "Seize", "Stop", "Jam", "Cross", "Blow", "Cut",
        ];
        const MORE: [&str; 4] = ["Recover", "Wipe", "Destroy", "Bring"];
        for id in 0..=11 {
            let specs = objective_specs(id);
            assert!((3..=5).contains(&specs.len()), "mission {id}");
            for s in specs {
                let first = s.label.split_whitespace().next().unwrap_or("");
                assert!(VERBS.contains(&first) || MORE.contains(&first), "mission {id} objective {} does not start with an action verb: {}", s.id, s.label);
                assert!(s.label.len() <= 36, "mission {id} objective {} too long ({}): {}", s.id, s.label.len(), s.label);
                assert!(s.label.is_ascii());
            }
        }
    }

    #[test]
    fn range_has_its_own_training_dossier() {
        let m = range_mission(2014);
        assert_eq!(m.id, crate::def::RANGE_LEVEL_ID);
        assert!(m.briefing.iter().any(|p| p.contains("[M]")), "the briefing tells how to leave");
        assert!(objective_specs(crate::def::RANGE_LEVEL_ID).is_empty(), "no objectives on the range");
        assert!(RANGE_DRILLS.iter().all(|d| d.len() <= 40));
        for p in &m.briefing {
            assert!(p.len() > 150 && !p.contains("  ") && p.is_ascii());
        }
    }

    #[test]
    fn entrance_ids_are_unique_and_squads_small() {
        let mut used = 0;
        for id in 1..=11 {
            let list = entrances(id);
            used += usize::from(!list.is_empty());
            let mut ids: Vec<u32> = list.iter().map(|e| e.id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), list.len());
            assert!(list.iter().all(|e| (1..=4).contains(&e.roles.len())));
        }
        assert!(used >= 5, "entrances in {used} missions");
    }
}
