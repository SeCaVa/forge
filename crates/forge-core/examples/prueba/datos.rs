//! What the game is made of, changed: two of its Pokémon, a move and an item, two moves and two items that are new,
//! and every rule of «Las reglas».

use forge_core::host::Host;
use forge_core::pokemon::game::{self, Change, Turn};
use forge_core::pokemon::{self, Dex, How, Learned, Look, Monster};
use forge_core::project::Project;
use forge_core::rules::{self, Cap, Poison, Rivals, Rules, Share, Speed, Wits};
use forge_core::{items, moves};

type Res<T> = Result<T, String>;

/// Whose moves, items and strength are the ones of the game: the same ones in both games.
const POKEMON: &str = "SPECIES_POLIWHIRL";
const COSTUMED: &str = "SPECIES_PIKACHU";
const MOVE: &str = "MOVE_TACKLE";
const ITEM: &str = "ITEM_POTION";

/// Made up, and with nothing but plain letters: they are looked for in the game letter by letter.
const NAME: &str = "Charquito";
const RENAMED: &str = "Rayito";
const OWN: &str = "Aprendiz";
const MOVED: &str = "Porrazo Forja";
const MOVES: [&str; 2] = ["Llama Forja", "Segunda Forja"];
const JUICE: [&str; 2] = ["Zumo Forja", "Zumos Forja"];
/// One, and several of them as a game in Spanish and one in English say it by themselves.
const SOUP: [&str; 3] = ["Caldo Forja", "Caldos Forja", "Caldo Forjas"];
const LETTER: &str = "Carta Forja";
/// No Pokémon of the game has these.
const STATS: [u32; 6] = [91, 97, 89, 83, 101, 87];
const CAP: [u32; 9] = [11, 17, 23, 29, 37, 41, 43, 47, 59];

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

/// Every rule but the ones that cannot go together: the experience goes to the team with its item.
fn all_the_rules() -> Rules {
    Rules {
        rivals: Rivals { wits: Some(Wits::Expert), no_items: true, level: 25 },
        cap: Some(Cap { levels: CAP, little: false }),
        share: Some(Share::Item),
        no_bag: true,
        free_hms: true,
        forget_hms: true,
        lasting_machines: true,
        poison: Some(Poison::Faint),
        shiny: Some(512),
        walk_indoors: true,
        same_light: true,
        speed: Some(Speed::Fastest),
        ..Default::default()
    }
}

/// Everything this part offers, with the functions the app calls.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();

    // The moves first: the Pokémon learn them.
    let one = moves::Said {
        name: some(MOVED),
        kind: some("TYPE_GHOST"),
        power: Some(77),
        accuracy: Some(93),
        pp: Some(13),
        category: Some(moves::Category::Special),
        text: some("Lo cambia SeCaVa Forge para probar."),
    };
    let kept = named("cambiar un movimiento", moves::change(host, root, MOVE, one.clone()))?;
    if kept != one {
        return Err(format!("el movimiento no se guarda como se pide: {kept:?}"));
    }
    let new = |name: &str, says: moves::Said| {
        let own = moves::Own {
            base: "MOVE_FLAMETHROWER".into(),
            says: moves::Said { name: some(name), ..says },
            ..Default::default()
        };
        named(name, moves::save(host, root, own))
    };
    let strong = moves::Said {
        kind: some("TYPE_WATER"),
        power: Some(123),
        accuracy: Some(87),
        pp: Some(3),
        text: some("Quema con agua, y solo existe aquí."),
        ..Default::default()
    };
    let learned = moves::constant(&new(MOVES[0], strong)?.id);
    new(MOVES[1], Default::default())?;

    // The items: one of the game's, one like it and one that is only for a story.
    let juice = items::Said {
        name: some(JUICE[0]),
        plural: some(JUICE[1]),
        text: some("Recupera 33 PS."),
        price: Some(321),
        amount: Some(33),
    };
    named("cambiar un objeto", items::change(host, root, ITEM, juice))?;
    let soup = items::Said { name: some(SOUP[0]), price: Some(123), amount: Some(35), ..Default::default() };
    let soup = items::Own { base: some(ITEM), says: soup, ..Default::default() };
    let soup = named("un objeto nuevo", items::save(host, root, soup))?;
    if soup.says.plural.as_deref().is_some_and(|p| !SOUP[1..].contains(&p)) {
        return Err(format!("el plural de {} no es {}: {soup:?}", SOUP[0], SOUP[1]));
    }
    let letter = items::Said { name: some(LETTER), text: some("Alguien la espera."), ..Default::default() };
    let letter = items::Own { says: letter, ..Default::default() };
    named("un objeto de la historia", items::save(host, root, letter))?;

    // A Pokémon of the game with everything another way, and one that has other forms.
    let was = named("leer un Pokémon del juego", game::original(host, root, POKEMON))?;
    let mut turns = was.turns.clone();
    turns.first_mut().ok_or("no se convierte en nada")?.how = Some(How::Level { level: 9 });
    turns.push(Turn { species: "SPECIES_TORCHIC".into(), how: Some(How::Friendship) });
    let learn = |level: u32, id: &str| Learned { level, id: id.into() };
    let change = Change {
        name: some(NAME),
        types: Some(vec!["TYPE_ICE".into()]),
        stats: Some(STATS),
        abilities: Some(["ABILITY_TORRENT".into(), "ABILITY_NONE".into(), "ABILITY_NONE".into()]),
        moves: Some(vec![learn(1, MOVE), learn(5, &learned), learn(9, "MOVE_SURF")]),
        dex: Some(Dex {
            category: "Forjado".into(),
            height: 13,
            weight: 222,
            text: "SeCaVa Forge lo ha cambiado entero para esta prueba.".into(),
        }),
        evolves: Some(turns),
        catch: Some(7),
        exp: Some(333),
        motion: Default::default(),
        forms: Vec::new(),
    };
    named("cambiar un Pokémon del juego", game::change(host, root, POKEMON, change))?;
    let other = Change { name: some(RENAMED), ..Default::default() };
    let forms = named("cambiar el nombre a otro", game::change(host, root, COSTUMED, other))?.forms;
    if forms.is_empty() {
        return Err(format!("{COSTUMED} no ha cambiado el nombre a sus otras formas"));
    }
    // One of the person's own learns the new move, and is like the changed one in all the rest.
    let own = Monster {
        id: String::new(),
        slot: 0,
        name: OWN.into(),
        base: POKEMON.into(),
        look: Look::Same,
        hand: Default::default(),
        types: None,
        stats: None,
        abilities: None,
        moves: Some(vec![learn(1, &learned)]),
        dex: None,
        evolves: Vec::new(),
        from: None,
        motion: Default::default(),
    };
    named("un Pokémon propio", pokemon::save(host, root, own, None, None))?;

    let game = project.manifest.game;
    let can = named("las reglas", rules::view(host, root, game))?;
    if can.available.is_empty() || can.leaders.len() != CAP.len() {
        return Err(format!("faltan reglas en este motor: {can:?}"));
    }
    named("guardar las reglas", rules::save(host, root, game, all_the_rules()))?;

    let issues = named("Pokémon del juego", game::view(host, root))?.issues;
    if !issues.is_empty() {
        return Err(format!("los Pokémon del juego tienen problemas: {issues:?}"));
    }
    Ok(())
}

/// Everything as the game brings it, one thing at a time.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    named("devolver las reglas", rules::save(host, root, project.manifest.game, Rules::default()))?;
    for id in [POKEMON, COSTUMED] {
        named("devolver un Pokémon", game::change(host, root, id, Change::default()))?;
    }
    for own in named("Pokémon propios", pokemon::load(host, root))?.iter().filter(|m| m.name == OWN) {
        named("quitar un Pokémon", pokemon::remove(host, root, &own.id))?;
    }
    named("devolver un movimiento", moves::change(host, root, MOVE, Default::default()))?;
    for own in named("movimientos propios", moves::own(host, root))? {
        named("quitar un movimiento", moves::remove(host, root, &own.id))?;
    }
    named("devolver un objeto", items::change(host, root, ITEM, Default::default()))?;
    for own in named("objetos propios", items::view(host, root))?.own {
        named("quitar un objeto", items::remove(host, root, &own.id))?;
    }
    // Nothing is left to say of any of them.
    let left = [
        ("movimientos", !named("movimientos", moves::view(host, root))?.changed.is_empty()),
        ("objetos", !named("objetos", items::view(host, root))?.changed.is_empty()),
        ("Pokémon", !named("Pokémon del juego", game::load(host, root))?.is_empty()),
    ];
    if let Some((what, _)) = left.iter().find(|(_, left)| *left) {
        return Err(format!("quedan {what} cambiados después de devolverlo todo"));
    }
    Ok(())
}

// ---------------------------------------------------------------- inside the game

/// A text of plain letters as the game keeps it.
fn letters(text: &str) -> Vec<u8> {
    let one = |c: char| match c {
        'A'..='Z' => 0xBB + (c as u8 - b'A'),
        'a'..='z' => 0xD5 + (c as u8 - b'a'),
        '0'..='9' => 0xA1 + (c as u8 - b'0'),
        '.' => 0xAD,
        ',' => 0xB8,
        _ => 0,
    };
    text.chars().map(one).collect()
}

/// A whole text: the letters and the end.
fn whole(text: &str) -> Vec<u8> {
    let mut out = letters(text);
    out.push(0xFF);
    out
}

/// The compiled game, to read the lists of the engine as the engine reads them (`include/move.h`, `item.h` and
/// `pokemon.h`: they say the same in every version Forge works with).
struct Rom<'a> {
    bytes: &'a [u8],
    names: &'a str,
}

impl Rom<'_> {
    fn byte(&self, at: usize) -> usize {
        self.bytes.get(at).copied().unwrap_or_default().into()
    }

    fn half(&self, at: usize) -> usize {
        self.byte(at) | self.byte(at + 1) << 8
    }

    fn word(&self, at: usize) -> usize {
        self.half(at) | self.half(at + 2) << 16
    }

    /// Where a word of the game says something is.
    fn follow(&self, at: usize) -> Option<usize> {
        self.word(at).checked_sub(0x0800_0000).filter(|to| *to < self.bytes.len())
    }

    fn says(&self, at: Option<usize>, text: &str) -> bool {
        at.and_then(|at| self.bytes.get(at..)).is_some_and(|b| b.starts_with(&letters(text)))
    }

    fn all(&self, what: &[u8]) -> Vec<usize> {
        let first = what[0];
        let starts = self.bytes.iter().enumerate().filter(|(_, b)| **b == first).map(|(i, _)| i);
        starts.filter(|i| self.bytes[*i..].starts_with(what)).collect()
    }

    /// Where a name is in the game: from the list of the linker (`.map`), or from `nm` or `objdump -t`.
    fn address(&self, name: &str) -> Res<usize> {
        let of = |line: &str| {
            let words: Vec<&str> = line.split_whitespace().collect();
            (words.last() == Some(&name)).then_some(())?;
            let at = usize::from_str_radix(words.first()?.trim_start_matches("0x"), 16).ok()?;
            (0x0800_0000..0x0A00_0000).contains(&at).then(|| at - 0x0800_0000)
        };
        self.names.lines().find_map(of).ok_or_else(|| format!("no se sabe dónde está {name}"))
    }

    /// The entry of the list that starts at `list` whose name, that is `field` bytes into it, is `text`.
    fn entry(&self, list: usize, field: usize, text: &str) -> Res<usize> {
        let mut found = Vec::new();
        for name in self.all(&whole(text)) {
            let says = (0x0800_0000 + name as u32).to_le_bytes();
            found.extend(self.all(&says).into_iter().filter(|at| at % 4 == 0 && *at >= list + field));
        }
        // The nearest one: the texts of other places come later.
        found.into_iter().min().map(|at| at - field).ok_or_else(|| format!("«{text}» no está en su lista"))
    }
}

fn is<T: PartialEq + std::fmt::Debug>(what: &str, now: T, wanted: T) -> Res<()> {
    if now == wanted {
        return Ok(());
    }
    Err(format!("{what}: en el juego es {now:?} y tiene que ser {wanted:?}"))
}

/// The class of a move that goes by the special attack: the game counts from the one of no class.
const SPECIAL: usize = 2;

/// Looks inside the compiled game for what [`poner`] did. `simbolos`: what each thing is called and where it is, as
/// the `.map` next to the ROM says it.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let rom = Rom { bytes: rom, names: simbolos };

    // The moves: `struct MoveInfo` begins with where its name and its description are, and then the numbers.
    let list = rom.address("gMovesInfo")?;
    let numbers = |at: usize| {
        let (first, second) = (rom.word(at + 8), rom.word(at + 12));
        (first >> 21 & 3, first >> 23, second & 0x7F, second >> 16 & 0xFF)
    };
    let tackle = rom.entry(list, 0, MOVED)?;
    is("el texto del movimiento", rom.says(rom.follow(tackle + 4), "Lo cambia SeCaVa"), true)?;
    is("el movimiento (clase, potencia, precisión y PP)", numbers(tackle), (SPECIAL, 77, 93, 13))?;
    let (one, two) = (rom.entry(list, 0, MOVES[0])?, rom.entry(list, 0, MOVES[1])?);
    let each = two.checked_sub(one).filter(|n| *n > 16).ok_or("los movimientos nuevos no van seguidos")?;
    is("la clase, potencia, precisión y PP del nuevo", numbers(one), (SPECIAL, 123, 87, 3))?;
    is("el efecto del nuevo y el del otro igual", rom.half(one + 8), rom.half(two + 8))?;
    is("los movimientos no van en su sitio", ((one - list) % each, (tackle - list) % each), (0, 0))?;
    let (new, tackle) = ((one - list) / each, (tackle - list) / each);

    // The items: `struct ItemInfo`.
    let list = rom.address("gItemsInfo")?;
    let heals = |at: usize| rom.follow(at + 16).map_or(0, |effect| rom.byte(effect + 6));
    let (juice, soup, letter) =
        (rom.entry(list, 20, JUICE[0])?, rom.entry(list, 20, SOUP[0])?, rom.entry(list, 20, LETTER)?);
    is("el precio y lo que cura el objeto cambiado", (rom.word(juice), heals(juice)), (321, 33))?;
    is("el precio y lo que cura el objeto nuevo", (rom.word(soup), heals(soup)), (123, 35))?;
    is("el plural del cambiado", rom.says(rom.follow(juice + 24), JUICE[1]), true)?;
    is("el plural del nuevo", SOUP[1..].iter().any(|p| rom.says(rom.follow(soup + 24), p)), true)?;
    is("lo que se dice del cambiado", rom.says(rom.follow(juice + 12), "Recupera 33"), true)?;
    is("lo que se dice de la carta", rom.says(rom.follow(letter + 12), "Alguien la"), true)?;
    // What is for a story goes with the important things, that are not sold, thrown away or used up.
    is("el bolsillo de la carta", rom.byte(letter + 30) >> 3, 4)?;

    // The Pokémon: `struct SpeciesInfo` begins with the numbers, the speed before the special ones.
    let [hp, attack, defense, special, resistance, speed] = STATS.map(|n| n as u8);
    let species = rom.address("gSpeciesInfo")?;
    let strong = rom.all(&[hp, attack, defense, speed, special, resistance]);
    let [at, copy] = strong[..] else {
        return Err(format!("la fuerza del Pokémon cambiado está {} veces, y van dos: él y el propio", strong.len()));
    };
    is("los dos están en la lista", at > species && copy > at, true)?;
    for (who, at) in [(NAME, at), (OWN, copy)] {
        is("los tipos", (rom.byte(at + 6) == rom.byte(at + 7), rom.byte(at + 6) > 0), (true, true))?;
        is("lo difícil de atrapar y la experiencia", (rom.byte(at + 8), rom.half(at + 10)), (7, 333))?;
        let near = &rom.bytes[at..at + 80];
        for text in [who, "Forjado"] {
            is(text, near.windows(text.len() + 1).any(|w| w == whole(text)), true)?;
        }
    }
    if rom.all(&whole(RENAMED)).len() < 2 {
        return Err(format!("{RENAMED} no se llama así en todas sus formas"));
    }
    let learn = |list: &[(usize, usize)]| -> Vec<u8> {
        list.iter().flat_map(|(level, id)| [*id as u16, *level as u16]).flat_map(u16::to_le_bytes).collect()
    };
    is("lo que aprende el cambiado", rom.all(&learn(&[(1, tackle), (5, new)])).is_empty(), false)?;

    // The rules: what is a list or a piece of code of its own. The rest are single instructions of the engine.
    is("los topes de nivel", rom.all(&CAP.map(|n| n as u8)).is_empty(), false)?;
    rom.address("ForgeSabeMO")?;
    rom.address("ForgeAnadeMO")?;
    // Every machine is one of the things that are not used up.
    let each = letter.checked_sub(soup).filter(|n| *n > 30).ok_or("los objetos nuevos no van seguidos")?;
    let machines = (list..letter).step_by(each).filter(|at| rom.byte(at + 30) >> 3 == 2);
    let (kept, spent): (Vec<_>, Vec<_>) = machines.partition(|at| rom.byte(at + 30) & 3 == 1);
    is("las máquinas no se gastan", (kept.len() > 50, spent.len()), (true, 0))
}
