use super::*;
use crate::agents::{Asked, GLOBAL, Kind, Standing, doc_of, gate, holds as in_agents, round};
use crate::event::{DeviceId, DocAdd, Event, FolderAdd, Op, Said};
use crate::mirror::{self, Act, Desk, Grant, Here, Lands, Outside, Place, Texts, Ways, Why, due};
use crate::model::{FolderId, Kept};
use crate::veiled::Seal;
use ulid::Ulid;

pub(crate) const HERE: &str = "dev_here";
pub(crate) const THERE: &str = "dev_there";
pub(crate) const AGENT: &str = "dev_agent";
/// The mirrors of Agents bring nothing that is not a document yet.
struct Closed;

impl Outside for Closed {
    fn texts(&self, _: &Whose, _: &str, _: &Path, _: &str) -> Result<Texts, Why> {
        Err(Why::Shut)
    }

    fn takes(&self, _: &Whose, _: Lands) -> bool {
        false
    }

    fn keeps(&self, _: &Whose, _: &Kept) -> bool {
        false
    }

    fn seal(&self, _: String) -> Option<Seal> {
        None
    }
}

const APPLIES: &str = "---\napplyTo: \"**\"\n---\n";
const ALWAYS: &str = "---\ntrigger: always_on\n---\n";

/// The folder of each place, by hand and not read from the links, with the assistant it is turned off with.
pub(crate) const PLACES: [(&str, &str, &str); 12] = [
    ("claude", ".claude", "claude"),
    ("codex", ".codex", "codex"),
    ("agents", ".agents", "codex"),
    ("copilot", ".copilot", "copilot"),
    ("gemini", ".gemini", "gemini"),
    ("cursor", ".cursor", "cursor"),
    ("dsh", ".dsh", "dsh"),
    ("kiro", ".kiro", "kiro"),
    ("cline", ".cline", "cline"),
    ("antigravity", ".gemini/config", "antigravity"),
    ("antigravity-skills", ".gemini/config", "antigravity"),
    ("antigravity-own", ".gemini/antigravity", "antigravity"),
];

pub(crate) struct World {
    pub(crate) docs: tempfile::TempDir,
    pub(crate) data: tempfile::TempDir,
    pub(crate) home: tempfile::TempDir,
    pub(crate) state: State,
    pub(crate) ledger: Ledger,
    pub(crate) book: Book,
    pub(crate) root: FolderId,
    /// A place the person did not let Agents write in is not one of these.
    pub(crate) places: Vec<&'static str>,
    /// Skill folders with files of the person's own.
    pub(crate) theirs: Vec<&'static str>,
    pub(crate) me: &'static str,
    pub(crate) log: Vec<Event>,
    pub(crate) ms: i64,
}

pub(crate) fn whose() -> Whose {
    Whose {
        plugin: "one.example".into(),
        loose: false,
    }
}

pub(crate) fn world(places: &[&'static str]) -> World {
    let mut ledger = Ledger::fresh("machine-here");
    ledger.consent(true);
    let mut world = World {
        docs: tempfile::tempdir().unwrap(),
        data: tempfile::tempdir().unwrap(),
        home: tempfile::tempdir().unwrap(),
        state: State::default(),
        ledger,
        book: Book::fresh("machine-here"),
        root: Ulid::generate(),
        places: places.to_vec(),
        theirs: Vec::new(),
        me: HERE,
        log: Vec::new(),
        ms: 0,
    };
    world.apply(
        AGENT,
        Op::DeviceJoin {
            d: DeviceId(AGENT.into()),
            k: Some(crate::event::DeviceKind::Agent),
            p: None,
        },
    );
    let d = FolderAdd {
        name: "AGENTS".into(),
        order: "a0".into(),
        parent: None,
        icon: Some(crate::agents::ICON.into()),
        color: None,
        computer: None,
    };
    let id = world.root;
    world.apply(HERE, Op::FolderAdd { id, d });
    for (_, folder, _) in PLACES.iter().filter(|one| places.contains(&one.0)) {
        std::fs::create_dir_all(world.home.path().join(folder)).unwrap();
    }
    world
}

pub(crate) fn rooms<'a>(roots: &'a [(&'static str, PathBuf, &'static str)]) -> Vec<Room<'a>> {
    let each = roots.iter();
    each.map(|(place, root, assistant)| Room {
        place,
        root,
        assistant,
    })
    .collect()
}

struct Nobody;

impl Desk for Nobody {
    fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
        Err(Why::Failed)
    }
}

impl World {
    pub(crate) fn apply(&mut self, who: &str, op: Op) {
        self.ms += 1;
        let at = jiff::Timestamp::from_millisecond(self.ms).unwrap();
        let event = Event::new(DeviceId(who.into()), at, op);
        self.state.apply(&event);
        self.log.push(event);
    }

    pub(crate) fn doc(&mut self, who: &str, address: &str, said: &str) -> String {
        let mut steps = address.splitn(3, '/');
        let level = steps.next().unwrap();
        let kind = match steps.next().unwrap() {
            "skill" => Kind::Skill,
            _ => Kind::Rule,
        };
        let name = steps.next().unwrap();
        let body = doc_of(level, kind, name, said.as_bytes()).unwrap();
        self.doc_as(who, &body, true)
    }

    pub(crate) fn doc_as(&mut self, who: &str, body: &str, agreed: bool) -> String {
        let device = DeviceId(who.into());
        let file = crate::docs::create(self.docs.path(), &device, body)
            .unwrap()
            .id;
        let said = match agreed {
            true => Said::of(body).agreed(),
            false => Said::of(body),
        };
        let d = DocAdd {
            file: file.clone(),
            order: "a0".into(),
            said: Some(said),
            folder: Some(self.root),
            ..Default::default()
        };
        self.apply(
            who,
            Op::DocAdd {
                id: Ulid::generate(),
                d,
            },
        );
        file
    }

    pub(crate) fn body(&self, file: &str) -> String {
        crate::docs::read(self.docs.path(), file).unwrap()
    }

    pub(crate) fn says(&mut self, who: &str, file: &str, body: &str, agreed: bool) {
        std::fs::write(self.docs.path().join(format!("{file}.md")), body).unwrap();
        let id = self.id(file);
        let d = match agreed {
            true => Said::of(body).agreed(),
            false => Said::of(body),
        };
        self.apply(who, Op::DocSaid { id, d });
    }

    pub(crate) fn id(&self, file: &str) -> Ulid {
        let mut all = self.state.docs.values();
        all.find(|one| one.file == file).unwrap().id
    }

    pub(crate) fn at(&self, named: &str) -> PathBuf {
        named
            .split('/')
            .fold(self.home.path().to_path_buf(), |at, step| at.join(step))
    }

    pub(crate) fn put(&self, named: &str, said: &str) {
        let at = self.at(named);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, said).unwrap();
    }

    pub(crate) fn files(&self) -> BTreeMap<String, String> {
        let mut all = BTreeMap::new();
        let mut left = vec![self.home.path().to_path_buf()];
        while let Some(dir) = left.pop() {
            for one in std::fs::read_dir(dir).unwrap().flatten() {
                match one.path().is_dir() {
                    true => left.push(one.path()),
                    false => {
                        let at = one.path();
                        let named = at.strip_prefix(self.home.path()).unwrap();
                        let named = named.to_string_lossy().replace('\\', "/");
                        all.insert(named, std::fs::read_to_string(&at).unwrap());
                    }
                }
            }
        }
        all
    }

    pub(crate) fn me(&self) -> DeviceId {
        DeviceId(self.me.into())
    }

    pub(crate) fn gate(&self) -> Gate {
        gate(&Asked {
            state: &self.state,
            docs: self.docs.path(),
            root: Some(self.root),
            ledger: &self.ledger,
            me: &self.me(),
        })
    }

    /// Where 1.61.1 writes a document, as `wiring/agents.rs` lays it.
    pub(crate) fn lands(&self, card: &Card) -> Vec<(&'static str, String, Option<&'static str>)> {
        let name = card.name.as_str();
        let skill = format!("skills/{name}");
        let stem = name.trim_end_matches(".md");
        let all = match (card.level.as_str(), card.kind) {
            (GLOBAL, Kind::Rule) => vec![
                ("claude", format!("rules/{name}"), None),
                (
                    "copilot",
                    format!("instructions/{stem}.instructions.md"),
                    Some(APPLIES),
                ),
                ("gemini", format!("shared-{name}"), None),
                ("antigravity", format!("rules/{name}"), Some(ALWAYS)),
            ],
            (GLOBAL, Kind::Skill) => [
                "agents",
                "claude",
                "kiro",
                "cline",
                "antigravity-skills",
                "antigravity-own",
            ]
            .map(|one| (one, skill.clone(), None))
            .to_vec(),
            ("codex" | "dsh", Kind::Skill) => vec![("agents", skill, None)],
            (level, kind) => {
                let place = PLACES.iter().find(|one| one.0 == level).unwrap().0;
                let named = if kind == Kind::Skill {
                    skill
                } else {
                    name.to_string()
                };
                vec![(place, named, None)]
            }
        };
        all.into_iter()
            .filter(|one| self.places.contains(&one.0))
            .collect()
    }

    pub(crate) fn targets(&self, gate: &Gate) -> Vec<Target> {
        let mut all: BTreeMap<String, Target> = BTreeMap::new();
        for piece in gate.admitted() {
            for (place, named, envelope) in self.lands(piece.card()) {
                let (_, folder, assistant) = PLACES.iter().find(|one| one.0 == place).unwrap();
                let at = self.at(&format!("{folder}/{named}"));
                let key = path_key(&at);
                let target = all.entry(key.clone()).or_insert_with(|| {
                    let root = self.at(folder);
                    let level = piece.card().level.as_str();
                    let own = self.places.iter().find(|one| **one == level);
                    let assistant = own.unwrap_or(assistant);
                    let mut target = gate.target(&self.ledger, root, at.clone(), assistant);
                    target.envelope = envelope;
                    target
                });
                if self
                    .ledger
                    .chosen(&key)
                    .is_none_or(|one| one == piece.file())
                {
                    target.put(piece);
                }
                let credited = self.ledger.applied_at(&at).next();
                let other = credited.is_some_and(|one| one != piece.file());
                let chosen = self.ledger.chosen(&key).is_some();
                let theirs = self.theirs.iter().any(|one| at.starts_with(self.at(one)));
                if theirs || !chosen && (target.pieces.len() > 1 || other) {
                    target.hold();
                }
            }
        }
        all.into_values().collect()
    }

    pub(crate) fn old_round(&mut self) -> Vec<Standing> {
        let targets = self.targets(&self.gate());
        round(self.data.path(), &mut self.ledger, &targets)
    }

    /// A folder as a round spells the place that leads to it.
    pub(crate) fn led(&self, folder: &str) -> PathBuf {
        crate::linked::shown(&self.at(folder).canonicalize().unwrap()).into()
    }

    pub(crate) fn laid(&self) -> Laid {
        self.laid_by(&self.book)
    }

    pub(crate) fn laid_by(&self, book: &Book) -> Laid {
        let places = |_: &Whose, place: &str, _: Ways| {
            let (_, folder, _) = PLACES.iter().find(|one| one.0 == place).unwrap();
            match self.places.contains(&place) {
                true => Ok(Place {
                    root: self.led(folder),
                    plain: false,
                }),
                false => Err(Why::Unchosen),
            }
        };
        let here = Here {
            state: &self.state,
            root: self.docs.path(),
            cache: None,
            computer: &self.me(),
            reaches: &|_, kept, _| in_agents(&self.state, kept),
            owned: &|_, _| Ok(None),
            sees: &|_, _, _| true,
            places: &places,
            lets: &|_, _, _, _| Ok(()),
            may_call: &|_, _| Err(Why::Unagreed),
            calls: &|_, _, _| Err(Why::Unapproved),
            runs: &|_| false,
            outside: &Closed,
            keys: Default::default(),
        };
        due(&here, book)
    }

    pub(crate) fn told(&self) -> Option<Carried> {
        self.told_but(&[])
    }

    pub(crate) fn roots(&self) -> Vec<(&'static str, PathBuf, &'static str)> {
        PLACES
            .iter()
            .filter(|one| self.places.contains(&one.0))
            .map(|(place, folder, assistant)| (*place, self.at(folder), *assistant))
            .collect()
    }

    pub(crate) fn told_but(&self, unled: &[&str]) -> Option<Carried> {
        let gate = self.gate();
        let roots = self.roots();
        let rooms = rooms(&roots);
        let mut targets = self.targets(&gate);
        targets.retain(|one| !unled.contains(&one.assistant.as_str()));
        let old = Old {
            whose: &whose(),
            ledger: &self.ledger,
            gate: &gate,
            targets: &targets,
            rooms: &rooms,
        };
        carried(&old, &self.state, &self.laid())
    }

    pub(crate) fn set(&mut self) {
        self.set_but("");
    }

    pub(crate) fn set_but(&mut self, not: &str) {
        let all = links()
            .mirrors
            .into_iter()
            .filter(|(key, _)| key != not)
            .map(|(key, one)| (key, Some(one)))
            .collect();
        let now = jiff::Timestamp::from_millisecond(1).unwrap();
        let ops = self.state.mirroring(&self.me(), now, &whose(), all);
        for op in ops.unwrap() {
            self.apply(self.me, op);
        }
        let yes: Vec<(String, String)> = self
            .state
            .mirrors()
            .map(|one| (one.name(), one.print()))
            .collect();
        for (name, said) in yes {
            let grant = self.yes(said);
            self.book.grant(&name, Some(grant));
        }
    }

    /// The person's yes to what reads so, in every folder of the scene, there or not yet.
    pub(crate) fn yes(&self, said: String) -> Grant {
        let home = self.led("");
        let roots =
            (PLACES.iter()).map(|(place, folder, _)| (place.to_string(), home.join(folder)));
        Grant {
            said,
            roots: roots.collect(),
            ..Grant::default()
        }
    }

    pub(crate) fn go_over(&mut self) -> Carried {
        self.set();
        let all = self.told().unwrap();
        all.clone().into(&mut self.book);
        all
    }

    pub(crate) fn new_round(&mut self) -> BTreeMap<String, Act> {
        self.new_round_to(&mut Nobody)
    }

    pub(crate) fn new_round_to(&mut self, desk: &mut impl Desk) -> BTreeMap<String, Act> {
        let laid = self.laid();
        let things: Vec<_> = laid.due.iter().map(Due::thing).collect();
        let mut book = self.book.clone();
        let home = self.data.path().join("mirrors");
        book.keep(&home).unwrap();
        let told = mirror::round(&home, &mut book, &things, desk);
        self.book = book;
        told.into_iter()
            .map(|one| {
                let home = self.led("");
                let named = one.at.strip_prefix(home).unwrap();
                let named = named.to_string_lossy().replace('\\', "/");
                (format!("{named} {}", one.doc), one.act)
            })
            .collect()
    }

    pub(crate) fn everything_edited(&mut self) {
        let all: Vec<(String, Option<String>)> = self
            .state
            .docs
            .values()
            .map(|one| (one.file.clone(), one.agreed.clone()))
            .collect();
        for (file, agreed) in all {
            let body = self.body(&file);
            let approved = agreed.as_deref() == Some(crate::docs::print_of_text(&body).as_str());
            let Some(last) = body.rfind('.').filter(|_| approved) else {
                continue;
            };
            let now = format!("{}~{}", &body[..=last], &body[last + 1..]);
            self.says(self.me, &file, &now, true);
        }
    }
}

pub(crate) type Scene = (&'static str, fn() -> World);

pub(crate) const SCENES: [Scene; 11] = [
    ("bytes", bytes),
    ("for all", for_all),
    ("said no", said_no),
    ("turned off", turned_off_there),
    ("one of two off", one_of_two_off),
    ("chosen and off", chosen_and_off),
    ("moved outside", moved_outside),
    ("two for one", two_for_one),
    ("rivals", rivals),
    ("from elsewhere", from_elsewhere),
    ("held back", held_back),
];

fn bytes() -> World {
    let mut world = world(&[
        "claude", "codex", "agents", "copilot", "gemini", "cursor", "dsh",
    ]);
    for (address, said) in [
        ("claude/rule/CLAUDE.md", "Tests first.\n"),
        ("claude/rule/rules/crlf.md", "One.\r\nTwo.\r\n"),
        ("claude/rule/rules/mixed.md", "One.\r\nTwo.\nThree.\r\n"),
        ("claude/rule/rules/bom-open.md", "\u{feff}One.\r\nTwo."),
        (
            "claude/rule/rules/deep/fronted.md",
            "---\npaths: a\n---\n\nThere.\n",
        ),
        ("claude/skill/run/SKILL.md", "Run it.\n"),
        ("claude/skill/run/scripts/run.py", "a.b(1)\r\na.b(2)\r\n"),
        (
            "claude/skill/run/scripts/fence.sh",
            "cat <<E\n```\nin.side\n```\nE\n",
        ),
        ("codex/rule/AGENTS.md", "Codex.\n"),
        ("codex/rule/AGENTS.override.md", "Over it.\n"),
        ("codex/skill/one/SKILL.md", "Shared.\n"),
        ("dsh/skill/two/SKILL.md", "Shared too.\n"),
        ("dsh/rule/AGENTS.md", "Harness.\n"),
        ("copilot/rule/copilot-instructions.md", "Brief.\n"),
        ("copilot/rule/instructions/a.instructions.md", "One more.\n"),
        ("copilot/skill/three/SKILL.md", "Its own.\n"),
        ("gemini/rule/tisty-rules.md", "Gemini.\n"),
        ("gemini/rule/tisty-memory.md", "- Kept.\n"),
        ("gemini/skill/four/SKILL.md", "Its own.\n"),
        ("cursor/skill/five/SKILL.md", "Its own.\n"),
    ] {
        world.doc(HERE, address, said);
    }
    world
}

fn for_all() -> World {
    let mut world = world(&[
        "claude",
        "agents",
        "copilot",
        "gemini",
        "antigravity",
        "antigravity-own",
        "kiro",
    ]);
    for (name, said) in [
        ("style.md", "Spanish.\n"),
        ("crlf.md", "One.\r\nTwo.\r\n"),
        ("marked.md", "\u{feff}Marked.\n"),
        ("fronted.md", "---\npaths: a\n---\nWhere it fits.\n"),
    ] {
        let file = world.doc(HERE, &format!("global/rule/{name}"), said);
        world.ledger.take_rule(&file, true);
    }
    world.doc(HERE, "global/rule/never-applied.md", "No yes here.\n");
    world.doc(HERE, "global/skill/all/SKILL.md", "For all.\n");
    world.doc(HERE, "global/skill/all/a.py", "a.b(1)\n");
    world
}

fn said_no() -> World {
    let mut world = world(&["claude", "copilot", "kiro"]);
    let style = world.doc(HERE, "global/rule/style.md", "Spanish.\n");
    world.ledger.take_rule(&style, true);
    let no = world.doc(HERE, "claude/rule/rules/no.md", "Written once.\n");
    let waits = world.doc(HERE, "claude/rule/rules/waits.md", "It waited.\n");
    let left = world.doc(HERE, "claude/rule/rules/left.md", "Left with it.\n");
    world.old_round();
    world.ledger.take(&no, false);
    world.ledger.wait_all([waits.as_str()]);
    world.ledger.stay(&world.at(".claude/rules/left.md"));
    let body = world.body(&left).replace("Left", "Changed");
    world.says(HERE, &left, &body, true);
    world.put(".kiro/skills/theirs/notes.md", "By hand.\n");
    world.theirs.push(".kiro/skills/theirs");
    world.doc(HERE, "global/skill/theirs/SKILL.md", "Mine.\n");
    world
}

fn turned_off_there() -> World {
    let mut world = world(&["claude", "copilot"]);
    world.doc(HERE, "copilot/rule/copilot-instructions.md", "Brief.\n");
    world.doc(HERE, "claude/rule/CLAUDE.md", "Tests first.\n");
    world.old_round();
    world.ledger.turn("copilot", false);
    world.doc(
        HERE,
        "copilot/rule/instructions/a.instructions.md",
        "New.\n",
    );
    world
}

/// Both keep their skills in the shared folder, and each is turned off alone.
fn one_of_two_off() -> World {
    let mut world = world(&["codex", "dsh", "agents"]);
    world.doc(HERE, "codex/skill/one/SKILL.md", "Of Codex.\n");
    world.doc(HERE, "dsh/skill/two/SKILL.md", "Of the harness.\n");
    world.doc(HERE, "global/skill/all/SKILL.md", "For all.\n");
    world.old_round();
    world.ledger.turn("codex", false);
    world
}

fn chosen_and_off() -> World {
    let mut world = two_for_one();
    world.doc(HERE, "claude/rule/rules/a.md", "One.\n");
    world.old_round();
    world.ledger.turn("codex", false);
    world
}

fn moved_outside() -> World {
    let mut world = world(&["claude"]);
    let mut all = Vec::new();
    for name in ["file", "both", "gone", "blank", "doc"] {
        let address = format!("claude/rule/rules/{name}.md");
        all.push(world.doc(HERE, &address, "As written.\n"));
    }
    world.old_round();
    world.put(".claude/rules/file.md", "Changed outside.\n");
    world.put(".claude/rules/both.md", "Changed outside.\n");
    std::fs::remove_file(world.at(".claude/rules/gone.md")).unwrap();
    for (nth, now) in [(1, "Changed here.\n"), (3, "")] {
        let body = world.body(&all[nth]).replace("As written.\n", now);
        world.says(HERE, &all[nth], &body, true);
    }
    world.put(".claude/rules/strange.md", "It was there.\n");
    world.doc(HERE, "claude/rule/rules/strange.md", "Another thing.\n");
    world
}

fn two_for_one() -> World {
    let mut world = world(&["claude", "codex"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "Claude.\n");
    world.old_round();
    world.doc(HERE, "claude/rule/CLAUDE.md", "A rival nobody chose.\n");
    let first = world.doc(HERE, "codex/rule/AGENTS.md", "The first.\n");
    let second = world.doc(HERE, "codex/rule/AGENTS.md", "The chosen.\n");
    let place = path_key(&world.at(".codex/AGENTS.md"));
    world
        .ledger
        .choose(&place, &second, [first, second.clone()]);
    world
}

/// One that the old round never looked at names the same file as one that it writes.
fn rivals() -> World {
    let mut world = world(&["claude"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "Claude.\n");
    let no = world.doc(HERE, "claude/rule/CLAUDE.md", "Not on this computer.\n");
    world.ledger.take(&no, false);
    let body = doc_of("claude", Kind::Rule, "CLAUDE.md", b"Nobody approved it.\n").unwrap();
    world.doc_as(HERE, &body, false);
    world
}

fn from_elsewhere() -> World {
    let mut world = world(&["claude"]);
    for (name, here) in [
        ("taken", Some(true)),
        ("refused", Some(false)),
        ("asked", None),
    ] {
        let file = world.doc(THERE, &format!("claude/rule/rules/{name}.md"), "There.\n");
        if let Some(here) = here {
            world.ledger.take(&file, here);
        }
    }
    world
}

fn held_back() -> World {
    let mut world = world(&["claude"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "Tests first.\n");
    let later = world.doc(HERE, "claude/rule/rules/later.md", "Approved.\n");
    world.old_round();
    let body = world.body(&later).replace("Approved.", "Never approved.");
    world.says(HERE, &later, &body, false);
    world.doc(AGENT, "claude/rule/rules/by-an-agent.md", "Its own idea.\n");
    let mine = doc_of("claude", Kind::Rule, "rules/of-another.md", b"Theirs.\n").unwrap();
    let other = DeviceId(THERE.into());
    let theirs = crate::agents::meant_for(&mine, Some(&other)).unwrap();
    world.doc_as(HERE, &theirs, true);
    world
}

fn each(then: impl Fn(&str, World)) {
    for (name, scene) in SCENES {
        let mut world = scene();
        world.old_round();
        then(name, world);
    }
}

fn wrote(told: &BTreeMap<String, Act>) -> Vec<(&String, &Act)> {
    told.iter()
        .filter(|(_, act)| !matches!(act, Act::Rest | Act::Note | Act::Wait(_)))
        .collect()
}

#[test]
fn the_links_read_as_mirrors_and_each_names_a_place_there_is() {
    let all = links();
    assert_eq!(all.places.len(), PLACES.len());
    assert_eq!(all.mirrors.len(), 17);
    for (key, one) in &all.mirrors {
        assert_eq!(one.fits(), Ok(()), "{key}");
        let asks = !one.of.computers.is_empty() && one.of.marked.is_some();
        assert!(asks, "{key}: one of another computer would go out here");
        for target in &one.to {
            assert!(all.places.contains_key(&target.place), "{key}");
        }
    }
}

#[test]
fn going_over_no_file_moves_and_the_old_book_stays_as_it_was() {
    each(|name, mut world| {
        let (files, ledger) = (world.files(), world.ledger.clone());
        assert!(!files.is_empty(), "{name}");
        world.go_over();
        let told = world.new_round();
        assert_eq!(wrote(&told), [], "{name}");
        assert_eq!(world.files(), files, "{name}");
        assert_eq!(world.ledger, ledger, "{name}");
    });
}

#[test]
fn what_goes_out_next_is_what_the_old_round_would_have_sent() {
    for (name, scene) in SCENES {
        let mut old = scene();
        old.old_round();
        let mut new = scene();
        new.old_round();
        new.go_over();
        new.new_round();
        let was = old.files();
        old.everything_edited();
        old.old_round();
        new.everything_edited();
        new.new_round();
        let now = old.files();
        assert_eq!(new.files(), now, "{name}");
        assert_ne!(was, now, "{name}: nothing went out, so nothing was tried");
    }
}

#[test]
fn going_over_twice_is_going_over_once() {
    each(|name, mut world| {
        world.go_over();
        world.new_round();
        let (files, book) = (world.files(), world.book.clone());
        world.told().unwrap().into(&mut world.book);
        assert_eq!(world.book, book, "{name}");
        world.new_round();
        assert_eq!(world.files(), files, "{name}");
    });
}

#[test]
fn without_a_yes_of_this_computer_nothing_goes_over() {
    each(|name, mut world| {
        world.set();
        world.ledger.keep(world.data.path()).unwrap();
        let copied = Ledger::open(world.data.path(), "machine-other");
        let nameless = Ledger::fresh("");
        for ledger in [copied, nameless] {
            world.ledger = ledger;
            assert_eq!(world.told(), None, "{name}");
        }
    });
}

#[test]
fn an_assistant_turned_back_on_gets_all_that_was_off_with_it() {
    let mut world = turned_off_there();
    world.old_round();
    world.go_over();
    world.new_round();
    let off = |path: &str| world.files().contains_key(path);
    assert!(!off(".copilot/instructions/a.instructions.md"));
    for key in links().mirrors.keys() {
        let mirror = named(&whose(), key);
        let place = Some("copilot".to_owned());
        let doc = None;
        world.book.pause(Pause { mirror, doc, place }, false);
    }
    world.new_round();
    let files = world.files();
    assert_eq!(files[".copilot/instructions/a.instructions.md"], "New.\n");
}

#[test]
fn the_one_chosen_while_off_goes_on_once_turned_back_on() {
    let mut world = chosen_and_off();
    world.go_over();
    for key in ["codex-main", "codex-override"] {
        let mirror = named(&whose(), key);
        let place = Some("codex".to_owned());
        let doc = None;
        world.book.pause(Pause { mirror, doc, place }, false);
    }
    world.everything_edited();
    world.new_round();
    assert_eq!(world.files()[".codex/AGENTS.md"], "The chosen.~\n");
}

#[test]
fn only_what_the_person_stopped_in_agents_is_for_agents_to_let_go_on() {
    let mut world = world(&["claude", "codex"]);
    let no = world.doc(HERE, "claude/rule/rules/no.md", "Taken back.\n");
    let waits = world.doc(HERE, "claude/rule/rules/waits.md", "Nobody said.\n");
    world.doc(HERE, "codex/rule/AGENTS.md", "Of Codex.\n");
    let unread = "---\nagent: [claude/rule/rules/odd.md, sideways]\n---\nOdd.\n";
    let odd = world.doc_as(HERE, unread, true);
    world.ledger.take(&no, false);
    world.ledger.take(&odd, false);
    world.ledger.wait_all([waits.as_str()]);
    world.ledger.turn("codex", false);
    world.go_over();
    let whose_word = |key: &str, doc: Option<&str>, place: Option<&str>| {
        let doc = doc.map(|file| {
            let mut all = world.state.docs.values();
            all.find(|one| one.file == file).unwrap().id.to_string()
        });
        let place = place.map(str::to_owned);
        let mirror = named(&whose(), key);
        let mut all = world.book.pauses_of(&mirror);
        let found = all.find(|(one, _)| one.doc == doc && one.place == place);
        found.map(|(_, person)| person)
    };
    assert_eq!(whose_word("claude-rules", Some(&no), None), Some(false));
    assert_eq!(whose_word("claude-rules", Some(&odd), None), Some(true));
    assert_eq!(whose_word("claude-rules", Some(&waits), None), Some(true));
    assert_eq!(whose_word("codex-main", None, Some("codex")), Some(false));
}

#[test]
fn all_off_goes_over_as_one_pause_and_who_was_off_alone_stays_off() {
    let mut world = one_of_two_off();
    world.ledger.turn_all(false);
    world.go_over();
    world.everything_edited();
    let before = world.files();
    world.new_round();
    assert_eq!(world.files(), before);
    for (key, link) in &links().mirrors {
        let mirror = named(&whose(), key);
        let here = |at: &str| world.roots().iter().any(|(place, _, _)| *place == at);
        let here = link.to.iter().any(|to| here(&to.place));
        let of_all = |one: &Pause| one.doc.is_none() && one.place.is_none();
        let all: Vec<Pause> = (world.book.pauses_of(&mirror))
            .map(|(one, _)| one.clone())
            .collect();
        let whole = all.iter().filter(|one| of_all(one)).count();
        assert_eq!(whole, usize::from(here), "{key}");
        for one in all.into_iter().filter(of_all) {
            world.book.pause_aside(one, false);
        }
    }
    world.new_round();
    let now = world.files();
    let skill = |name: &str| format!(".agents/skills/{name}/SKILL.md");
    assert_eq!(now[&skill("one")], before[&skill("one")], "off by itself");
    assert_ne!(now[&skill("two")], before[&skill("two")]);
}

#[test]
fn what_waits_for_the_line_that_names_it_does_not_go_out() {
    let mut world = world(&["claude", "gemini"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "Claude.\n");
    world.doc(HERE, "gemini/rule/tisty-rules.md", "Gemini.\n");
    world.old_round();
    world.set();
    let all = world.told_but(&["gemini"]).unwrap();
    all.into(&mut world.book);
    world.everything_edited();
    world.new_round();
    let files = world.files();
    assert_eq!(files[".gemini/tisty-rules.md"], "Gemini.\n");
    assert_eq!(files[".claude/CLAUDE.md"], "Claude.~\n");
}

#[test]
fn what_another_plugin_mirrors_is_left_as_it_was() {
    let mut world = world(&["claude"]);
    world.doc(HERE, "claude/rule/CLAUDE.md", "Claude.\n");
    world.old_round();
    let other = Whose {
        plugin: "another.example".into(),
        loose: false,
    };
    let mut union = links().mirrors["claude-main"].clone();
    union.to[0].at = "copy.md".into();
    let all = vec![("copy".to_owned(), Some(union))];
    let now = jiff::Timestamp::from_millisecond(1).unwrap();
    for op in (world.state.mirroring(&world.me(), now, &other, all)).unwrap() {
        world.apply(HERE, op);
    }
    world.go_over();
    world.new_round();
    assert_eq!(world.files()[".claude/copy.md"], "Claude.\n");
}

#[test]
fn what_a_link_that_is_not_set_would_write_is_not_told_as_left_behind() {
    let mut world = world(&["claude"]);
    world.doc(HERE, "claude/rule/rules/a.md", "One.\n");
    world.old_round();
    world.set_but("claude-rules");
    assert_eq!(world.told().unwrap().behind, Vec::<PathBuf>::new());
    world.set();
    world.book = Book::fresh("machine-here");
    assert_eq!(world.told().unwrap().behind, Vec::<PathBuf>::new());
}

#[test]
fn of_two_spellings_the_one_the_old_round_reads_is_the_base() {
    let mut world = world(&["claude"]);
    let file = world.doc(HERE, "claude/rule/rules/a.md", "One.\n");
    let at = world.at(".claude").join("Rules/a.md");
    world.ledger.settle(&at, b"Long ago.\n");
    world.ledger.applied_to(&at, [file]);
    world.old_round();
    world.go_over();
    world.everything_edited();
    world.new_round();
    assert_eq!(world.files()[".claude/rules/a.md"], "One.~\n");
}

#[test]
fn a_file_whose_document_goes_to_it_no_more_is_told_and_left_as_it_is() {
    let mut world = world(&["claude"]);
    let moved = world.doc(HERE, "claude/rule/rules/was.md", "Moved.\n");
    let gone = world.doc(HERE, "claude/rule/rules/gone.md", "Deleted.\n");
    world.old_round();
    let body = world.body(&moved).replace("rules/was.md", "rules/now.md");
    world.says(HERE, &moved, &body, true);
    let id = world.id(&gone);
    world.apply(HERE, Op::DocDelete { id });
    world.old_round();
    let all = world.go_over();
    let left = ["gone", "was"].map(|one| world.at(&format!(".claude/rules/{one}.md")));
    assert_eq!(all.behind, left);
    let files = world.files();
    world.new_round();
    assert_eq!(world.files(), files);
    assert_eq!(files.len(), 3);
}

#[test]
fn a_document_nobody_can_read_now_leaves_its_file_alone_and_is_not_told_as_left_behind() {
    let mut world = world(&["claude"]);
    let file = world.doc(HERE, "claude/rule/rules/a.md", "Here.\r\n");
    world.old_round();
    let (body, files) = (world.body(&file), world.files());
    let at = world.docs.path().join(format!("{file}.md"));
    std::fs::remove_file(&at).unwrap();
    let all = world.go_over();
    assert_eq!(all.behind, Vec::<PathBuf>::new());
    world.new_round();
    std::fs::write(&at, body).unwrap();
    assert_eq!(wrote(&world.new_round()), []);
    assert_eq!(world.files(), files);
}

#[test]
fn back_from_an_earlier_tisty_what_it_wrote_last_is_what_both_said() {
    let mut world = world(&["claude"]);
    let file = world.doc(HERE, "claude/rule/CLAUDE.md", "One.\n");
    world.old_round();
    world.go_over();
    world.new_round();
    let kept = world.book.clone();

    let body = world.body(&file).replace("One.", "Two.");
    world.says(HERE, &file, &body, true);
    world.new_round();
    let newer = world.book.clone();
    assert_ne!(newer, kept);
    world.told().unwrap().into(&mut world.book);
    assert_eq!(world.book, newer, "the old book knew less");

    world.old_round();
    let body = body.replace("Two.", "Three.");
    world.says(HERE, &file, &body, true);
    world
        .ledger
        .settle(&world.at(".claude/CLAUDE.md"), b"Two.\n");
    world.old_round();
    assert_eq!(world.files()[".claude/CLAUDE.md"], "Three.\n");
    world.says(HERE, &file, &body.replace("Three.", "Four."), true);
    world.told().unwrap().into(&mut world.book);
    world.new_round();
    assert_eq!(world.files()[".claude/CLAUDE.md"], "Four.\n");
}
