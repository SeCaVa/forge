use super::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn word(one: &str) -> Word {
    Word { one: one.into(), ..Word::default() }
}

/// A world that has nothing to do with the original one, with words of another gender than the ones of the engine.
fn candela() -> Words {
    let words = [
        (Kind::Pokemon, Word { many: Some("Lumen".into()), ..word("Lumen") }),
        (Kind::Ball, word("Lucerna")),
        (Kind::Pokedex, word("Cuaderno")),
        (Kind::Trainer, word("Farolero")),
        (Kind::Center, word("Posada")),
        (Kind::Mart, word("Tienda")),
        (Kind::Bag, word("Zurrón")),
        (Kind::Region, Word { article: true, ..word("Valle de Candela") }),
    ];
    Words { words: words.into(), title: Some("CANDELA".into()), ..Words::default() }
}

fn say(words: &Words, base: Base, text: &str) -> String {
    let entries = list::entries(words, base, Game::Emerald);
    Table::new(&entries).say(text)
}

#[test]
fn a_word_changes_with_all_that_goes_with_it() {
    let es = |text: &str| say(&candela(), Base::Castellano, text);
    for (before, after) in [
        ("¡Un Pokémon salvaje!", "¡Un Lumen salvaje!"),
        ("LOS POKéMON", "LOS LUMEN"),
        ("¿Qué hacer con este {PKMN}?", "¿Qué hacer con este Lumen?"),
        ("Poké Ball y Super Balls", "Lucerna y Super Lucernas"),
        ("Una Ball mejor. ¡Lanza una ball!", "Una Lucerna mejor. ¡Lanza una lucerna!"),
        // The words around it are the ones of the other gender.
        ("La Pokédex está completa.", "El Cuaderno está completo."),
        ("Mira la PokéDex, a la Pokédex y de la nueva Pokédex", "Mira el Cuaderno, al Cuaderno y del nuevo Cuaderno"),
        ("Tu Pokédex", "Tu Cuaderno"),
        ("Voy al Centro Pokémon", "Voy a la Posada"),
        ("Sale del Centro Pokémon.", "Sale de la Posada."),
        ("Éste es el Centro Pokémon.", "Ésta es la Posada."),
        ("los Centros Pokémon", "las Posadas"),
        ("un entrenador y dos ENTRENADORES", "un farolero y dos FAROLEROS"),
        ("Las entrenadoras", "Las faroleras"),
        ("Hoenn es grande", "Valle de Candela es grande"),
        ("la región de Hoenn", "la región del Valle de Candela"),
        ("en todo Hoenn", "en todo el Valle de Candela"),
        ("un Pokéfan con el Pokérus", "un Fan con el Virus"),
        ("Entre. Guay", "Farole. Guay"),
        ("Guardas la Poción en la Mochila.", "Guardas la Poción en el Zurrón."),
        ("¡La Mochila está llena! Tu propia mochila", "¡El Zurrón está lleno! Tu propio zurrón"),
        ("Mochila llena: a la Mochila", "Zurrón lleno: al Zurrón"),
        (
            "Tienes la Mochila repleta. ¡Vaya, tu Mochila\\nparece llena!",
            "Tienes el Zurrón repleto. ¡Vaya, tu Zurrón\\nparece lleno!",
        ),
        (
            "con una mochila bien cargada, una Mochila como la tuya",
            "con un zurrón bien cargado, un Zurrón como el tuyo",
        ),
        ("La Mochila Pirámide será la que lleves", "El Zurrón Pirámide será el que lleves"),
        ("Lucha{CLEAR_TO 56}Mochila\\nPokémon{CLEAR_TO 56}Huir", "Lucha{CLEAR_TO 56}Zurrón\\nLumen{CLEAR_TO 56}Huir"),
        ("Mochila Escape, la Mochila Escape", "Mochila Escape, la Mochila Escape"),
        ("Dame tu Mochila, por favor. La pondremos allí", "Dame tu Zurrón, por favor. Lo pondremos allí"),
        ("La Super Ball y una Ball", "La Super Lucerna y una Lucerna"),
        // And what is not one of them stays.
        ("{B_TRAINER1_NAME} usa Slowpoke y Bola Sombra", "{B_TRAINER1_NAME} usa Slowpoke y Bola Sombra"),
        ("Shadow Ball", "Shadow Ball"),
        ("El PC de Bill", "El PC de Bill"),
    ] {
        assert_eq!(es(before), after);
    }
    // The Pokémon said of «ella», with all that is said of them and of nothing else.
    let words = [(Kind::Pokemon, word("Criatura")), (Kind::Trainer, word("Guía"))];
    let ella = Words { words: words.into(), ..Words::default() };
    for (before, after) in [
        ("Esto es lo que llamamos un “Pokémon”", "Esto es lo que llamamos una “Criatura”"),
        ("a los Pokémon debilitados", "a las Criaturas debilitadas"),
        ("Los tres Pokémon distintos", "Las tres Criaturas distintas"),
        ("todos esos Pokémon y otros dos Pokémon", "todas esas Criaturas y otras dos Criaturas"),
        ("un solo Pokémon, el otro Pokémon", "una sola Criatura, la otra Criatura"),
        ("mi querido Pokémon", "mi querida Criatura"),
        ("¡Un gran Pokémon, muy raro!", "¡Una gran Criatura, muy raro!"),
        ("Tu Pokémon está envenenado.", "Tu Criatura está envenenada."),
        ("Los Pokémon heridos\\no debilitados", "Las Criaturas heridas\\no debilitadas"),
        ("busco Pokémon raros", "busco Criaturas raras"),
        ("uno de tus Pokémon", "una de tus Criaturas"),
        ("los 5 Pokémon", "las 5 Criaturas"),
        ("AL POKéMON", "A LA CRIATURA"),
        // What is of the Pokémon is not one of them.
        ("los combates Pokémon raros", "los combates Criatura raros"),
        ("El otro combate, los dos, un raro objeto", "El otro combate, los dos, un raro objeto"),
        ("a tus Pokémon buenos movimientos", "a tus Criaturas buenos movimientos"),
        ("los Pokémon y nuevos amigos", "las Criaturas y nuevos amigos"),
        ("un buen entrenador Pokémon novato", "una buena guía Criatura novata"),
        ("Los entrenadores Pokémon novatos", "Las guías Criatura novatas"),
        // What is next to it and is of something else.
        ("Con sólo un Pokémon, sólo Pokémon salvajes", "Con sólo una Criatura, sólo Criaturas salvajes"),
        ("El tipo es igual que el del Pokémon anterior", "El tipo es igual que el de la Criatura anterior"),
        ("igual al del Pokémon, el mismo del Pokémon", "igual al de la Criatura, el mismo de la Criatura"),
        ("Me gusta mucho el Pokémon. De nuevo un Pokémon", "Me gusta mucho la Criatura. De nuevo una Criatura"),
        ("sobre todo el Pokémon, todo el Pokémon", "sobre todo la Criatura, toda la Criatura"),
        ("Las cenizas de mi Pokémon están guardadas.", "Las cenizas de mi Criatura están guardadas."),
        ("Los objetos de tu Pokémon son raros.", "Los objetos de tu Criatura son raros."),
        ("Los ataques de este Pokémon favoritos", "Los ataques de esta Criatura favoritos"),
        ("¡Las Cajas Pokémon están llenas!", "¡Las Cajas Criatura están llenas!"),
        ("Pokémon salvajes devoradores de bayas", "Criaturas salvajes devoradoras de bayas"),
        ("Los Pokémon salvajes devoradores de bayas", "Las Criaturas salvajes devoradoras de bayas"),
        ("El número de Pokémon necesario", "El número de Criaturas necesario"),
        // Several of them, with nothing before them, by what is said after.
        ("de Pokémon fuertes y Pokémon válidos", "de Criaturas fuertes y Criaturas válidas"),
        ("Los Pokémon son raros. Hay Pokémon que", "Las Criaturas son raras. Hay Criatura que"),
        ("Pokémon capturados ordenados\\nde", "Criaturas capturadas ordenadas\\nde"),
        ("Pokémon capturados y avistados \\nordenados", "Criaturas capturadas y avistadas\\nordenadas"),
        ("cierto Pokémon, buenos Pokémon", "cierta Criatura, buenas Criaturas"),
        ("NUEVOS ENTRENADORES CERTIFICADOS:", "NUEVAS GUÍAS CERTIFICADAS:"),
        ("muchos de los Pokémon, todos tus Pokémon", "muchas de las Criaturas, todas tus Criaturas"),
        ("el entrenador favorito", "la guía favorita"),
    ] {
        assert_eq!(say(&ella, Base::Castellano, before), after);
    }
    let words = [(Kind::Gym, word("Arena")), (Kind::Pokeblock, word("Baya")), (Kind::Pokenav, word("Brújula"))];
    let cosas = Words { words: words.into(), ..Words::default() };
    for (before, after) in [
        ("Ven de nuevo al Gimnasio", "Ven de nuevo a la Arena"),
        ("Tu Tubo de {POKEBLOCK}s está lleno", "Tu Tubo de Bayas está lleno"),
        ("algunos {POKEBLOCK}, un {POKEBLOCK} rojo", "algunas Bayas, una Baya roja"),
        ("un {POKEBLOCK} amarillo y los Pokénav", "una Baya amarilla y las Brújulas"),
    ] {
        assert_eq!(say(&cosas, Base::Castellano, before), after);
    }
    // Without changing from «él» to «ella», there are still several.
    let faro = Words { words: [(Kind::Pokemon, word("Farol"))].into(), ..Words::default() };
    for (before, after) in [
        ("los tres Pokémon y un Pokémon", "los tres Faroles y un Farol"),
        ("de Pokémon raros", "de Faroles raros"),
        ("todos los demás Pokémon", "todos los demás Faroles"),
        ("Pokémon salvajes", "Faroles salvajes"),
    ] {
        assert_eq!(say(&faro, Base::Castellano, before), after);
    }
    let en = [(Kind::Pokemon, word("Orb")), (Kind::Ball, word("Lantern")), (Kind::Bag, word("Satchel"))];
    let en = Words { words: en.into(), ..Words::default() };
    for (before, after) in [
        ("A wild POKéMON! A POKéMON!", "A wild ORB! An ORB!"),
        ("a Pokémon and many POKéMON", "an Orb and many ORBS"),
        ("threw a BALL and a GREAT BALL", "threw a LANTERN and a GREAT LANTERN"),
        ("SHADOW BALL, Shadow Ball, a ball", "SHADOW BALL, Shadow Ball, a ball"),
        ("Your BAG is full. Battle{CLEAR_TO 56}Bag", "Your SATCHEL is full. Battle{CLEAR_TO 56}Satchel"),
        ("I need a punching bag! Trash Bag", "I need a punching bag! Trash Bag"),
    ] {
        assert_eq!(say(&en, Base::Ingles, before), after);
    }
    // «PC» is not a shout.
    let pc = Words { words: [(Kind::Pc, word("Arcón"))].into(), ..Words::default() };
    assert_eq!(say(&pc, Base::Castellano, "el PC\\nde Bill"), "el Arcón\\nde Bill");
}

/// What is said further on, how many there are and what is said of something else.
#[test]
fn a_word_changes_as_far_as_what_is_said_of_it() {
    let of = |kind: Kind, one: &str| Words { words: [(kind, word(one))].into(), ..Words::default() };
    let es = |words: &Words, all: &[(&str, &str)]| {
        for (before, after) in all {
            assert_eq!(say(words, Base::Castellano, before), *after);
        }
    };
    es(
        &of(Kind::Pokemon, "Criatura"),
        &[
            ("Todos tus Pokémon serán curados.", "Todas tus Criaturas serán curadas."),
            (
                "¡Los Pokémon del equipo {B_EFF_TEAM1}\\nquedaron atrapados!",
                "¡Las Criaturas del equipo {B_EFF_TEAM1}\\nquedaron atrapadas!",
            ),
            ("El Pokémon no puede ser cambiado.", "La Criatura no puede ser cambiada."),
            ("Tu Pokémon todavía no está cualificado", "Tu Criatura todavía no está cualificada"),
            ("los Pokémon que estén paralizados", "las Criaturas que estén paralizadas"),
            ("los dos Pokémon con los que vas a combatir", "las dos Criaturas con las que vas a combatir"),
            ("Tus Pokémon son los más fuertes.", "Tus Criaturas son las más fuertes."),
            ("también pueden ser muy buenos amigos", "también pueden ser muy buenos amigos"),
            ("Un primitivo y raro Pokémon", "Una primitiva y rara Criatura"),
            ("¡Menudos Pokémon! ¿Qué Pokémon es mono?", "¡Menudas Criaturas! ¿Qué Criatura es mona?"),
            // How many there are, also when the game fills it in.
            ("has visto {STR_VAR_1} Pokémon", "has visto {STR_VAR_1} Criaturas"),
            ("30 Pokémon, 101 Pokémon, 1 Pokémon", "30 Criaturas, 101 Criaturas, 1 Criatura"),
            ("era un antiguo {STR_VAR_2} Pokémon", "era una antigua {STR_VAR_2} Criatura"),
            // What is said of something else.
            ("Subirse a un Pokémon es complicado.", "Subirse a una Criatura es complicado."),
            ("Mis Pokémon son mis únicos amigos.", "Mis Criaturas son mis únicos amigos."),
            ("El dueño de un Pokémon está contento.", "El dueño de una Criatura está contento."),
            ("El amigo de mi Pokémon es bueno.", "El amigo de mi Criatura es bueno."),
            ("Luchar sin Pokémon es malo.", "Luchar sin Criatura es malo."),
            ("Capturar un Pokémon es complicado.", "Capturar una Criatura es complicado."),
            ("Entrenar a este Pokémon será sencillo", "Entrenar a esta Criatura será sencillo"),
            ("el mundo de los Pokémon es raro", "el mundo de las Criaturas es raro"),
            ("Un Pokémon es algo único.", "Una Criatura es algo único."),
            ("Más de un Pokémon está debilitado.", "Más de una Criatura está debilitada."),
            ("¿Qué Pokémon es mono, redondo y blando?", "¿Qué Criatura es mona, redonda y blanda?"),
        ],
    );
    es(&of(Kind::Pc, "Máquina"), &[("El Buzón de tu PC está lleno.", "El Buzón de tu Máquina está lleno.")]);
    // Those of «ella» that go with «el».
    let alma = &of(Kind::Pokemon, "Alma");
    es(
        alma,
        &[
            ("El Pokémon está herido. Un Pokémon raro.", "El Alma está herida. Un Alma rara."),
            ("del Pokémon, todo el Pokémon, los Pokémon", "del Alma, toda el Alma, las Almas"),
            ("un nuevo Pokémon, tu Pokémon favorito", "una nueva Alma, tu Alma favorita"),
            ("el dueño de un Pokémon está contento", "el dueño de un Alma está contento"),
            ("subirse a un Pokémon es complicado", "subirse a un Alma es complicado"),
            ("los ataques de este Pokémon, el del Pokémon raro", "los ataques de esta Alma, el del Alma rara"),
            ("llamado “Pokémon”, un “Pokémon”", "llamado “Alma”, un “Alma”"),
        ],
    );
    es(&of(Kind::Pc, "Arca"), &[("mis Pokémon raros del PC", "mis Pokémon raros del Arca")]);
    es(
        &of(Kind::Ball, "Arca"),
        &[("La Ball, una Ball, a la Ball", "El Arca, un Arca, al Arca"), ("Usa otra de la Ball", "Usa otra del Arca")],
    );
    es(&of(Kind::Trainer, "Alma"), &[("la entrenadora, de la entrenadora", "el alma, del alma")]);
    let sea = Word { article: true, ..word("Alba") };
    let sea = Words { words: [(Kind::Region, sea)].into(), ..Words::default() };
    es(&sea, &[("en Hoenn, de Hoenn, todo Hoenn", "en el Alba, del Alba, toda el Alba")]);
    // What the person writes by hand with one of their words in it goes with what is before it too.
    let mut words = of(Kind::Pokemon, "Criatura");
    words.others = vec![Swap { from: "Pokémon musculoso".into(), to: "Criatura forzuda".into() }];
    es(&words, &[("Si un Pokémon musculoso aprendiera", "Si una Criatura forzuda aprendiera")]);
    // Unless it is only what the thing is of.
    words.others = vec![Swap { from: "combate Pokémon".into(), to: "duelo de Criaturas".into() }];
    es(&words, &[("Un combate Pokémon, los combate Pokémon", "Un duelo de Criaturas, los duelo de Criaturas")]);
    words.others = vec![Swap { from: "Pokémon salvaje".into(), to: "Fiera Criatura".into() }];
    es(&words, &[("Cuando un Pokémon salvaje está herido", "Cuando una Fiera Criatura está herida")]);
    // Who is said to be tired is what goes before, that is another word of theirs.
    let both = [(Kind::Trainer, word("Guía")), (Kind::Gym, word("Arena")), (Kind::Pc, word("Máquina"))];
    es(
        &Words { words: both.into(), ..Words::default() },
        &[
            ("El entrenador del Gimnasio está cansado.", "La guía de la Arena está cansada."),
            ("El dueño del Gimnasio está cansado.", "El dueño de la Arena está cansado."),
            ("De tu PC está lleno el buzón.", "De tu Máquina está lleno el buzón."),
        ],
    );

    let creature = of(Kind::Pokemon, "Creature");
    for (before, after) in [
        (
            "Your POKéMON have been healed. My POKéMON are fine.",
            "Your CREATURES have been healed. My CREATURES are fine.",
        ),
        ("Sightings of this Pokémon have occurred", "Sightings of this Creature have occurred"),
        ("a certain Pokémon, certain Pokémon", "a certain Creature, certain Creatures"),
        ("If a muscular POKéMON were to learn it", "If a muscular CREATURE were to learn it"),
        ("you've seen {STR_VAR_1} POKéMON", "you've seen {STR_VAR_1} CREATURES"),
        ("Does your POKéMON have a name?", "Does your CREATURE have a name?"),
        ("You need twenty-one more POKéMON!", "You need twenty-one more CREATURES!"),
        ("Should a Pokémon have one more Pokémon?", "Should a Creature have one more Creature?"),
    ] {
        assert_eq!(say(&creature, Base::Ingles, before), after);
    }
    let gym =
        Words { words: [(Kind::Pokemon, word("Creature")), (Kind::Gym, word("Arena"))].into(), ..Words::default() };
    assert_eq!(say(&gym, Base::Ingles, "This POKéMON GYM is closed."), "This ARENA is closed.");
}

#[test]
fn a_word_in_two_lines_leaves_them_as_they_were() {
    let es = |text: &str| say(&candela(), Base::Castellano, text);
    for (before, after) in [
        ("en un Centro\\nPokémon de aquí", "en una Posada\\nde aquí"),
        // With fewer words, the end of the line goes to the next space.
        ("¿El Centro\\nPokémon? Ve ya", "¿La Posada?\\nVe ya"),
        ("Centro\\nPokémon. Ve ya", "Posada.\\nVe ya"),
        // Or it is not needed, and the one after it is now the first.
        ("ve al Centro\\nPokémon.\\lYa verás", "ve a la Posada.\\nYa verás"),
        ("un\\nCentro\\lPokémon.\\lYa", "una\\nPosada.\\lYa"),
        ("Centro\\nPokémon.\\lYa", "Posada.\\nYa"),
        ("Centro\\nPokémon.\\pYa", "Posada.\\pYa"),
        ("mira la\\nPokédex", "mira el\\nCuaderno"),
        ("mira en la\\nPokédex, a\\lla Pokédex", "mira en el\\nCuaderno, al\\lCuaderno"),
        ("Una Poké\\nBall roja", "Una Lucerna\\nroja"),
    ] {
        assert_eq!(es(before), after, "{before}");
    }
}

/// A box of a speech that is cut in other places is that box, and not a piece of a longer one.
#[test]
fn a_box_is_cut_only_when_it_is_whole() {
    let entries = [Entry::new("Los Pokémon de aquí", "Los Lumen\\nde aquí"), Entry::new("Pokémon", "Lumen")];
    let table = Table::new(&entries);
    for (before, after) in [
        ("Los Pokémon\\nde aquí", "Los Lumen\\nde aquí"),
        ("Ya.\\pLos Pokémon de\\naquí\\p¡Oh!", "Ya.\\pLos Lumen\\nde aquí\\p¡Oh!"),
        ("Los Pokémon de aquí$", "Los Lumen\\nde aquí$"),
        ("Mira: Los Pokémon de aquí", "Mira: Los Lumen de aquí"),
        ("Los Pokémon de aquí son", "Los Lumen de aquí son"),
        ("Los Pokémon\\pde aquí", "Los Lumen\\pde aquí"),
    ] {
        assert_eq!(table.say(before), after);
    }
    let font = Font::parse("'a' = D5\n", "");
    // An order with a space inside is one thing.
    assert_eq!(apart("a {PAUSE 96} b"), ["a", "{PAUSE 96}", "b"]);
    assert_eq!(width(&font, "{PAUSE 96}"), 0);
}

#[test]
fn only_the_texts_of_a_file_change() {
    let entries = list::entries(&candela(), Base::Castellano, Game::Emerald);
    let table = Table::new(&entries);
    let c = "#include \"Pokémon.h\"\n// un Pokémon\nconst u8 gA[] = _(\"un Centro\\n\"\n    \"Pokémon de\");\nx = COMPOUND_STRING( \"Poké Ball\" );\nDebug(\"Pokémon\"); s_(\"Pokémon\"); __(\"Pokémon\");\n";
    let after = "#include \"Pokémon.h\"\n// un Pokémon\nconst u8 gA[] = _(\"una Posada\"\n    \"\\nde\");\nx = COMPOUND_STRING( \"Lucerna\" );\nDebug(\"Pokémon\"); s_(\"Pokémon\"); __(\"Lumen\");\n";
    assert_eq!(table.file(c), after);
    let script = "\t.include \"data/Pokémon.inc\"\nPokémon_Text:\n\t.string \"Al Centro\\n\"\n\t.string \"Pokémon.$\"\n\n\t.string \"Pokémon\", 13\n\t.braille \"Pokémon\"\n";
    let after = "\t.include \"data/Pokémon.inc\"\nPokémon_Text:\n\t.string \"A la Posada\"\n\t.string \".$\"\n\n\t.string \"Lumen\", 13\n\t.braille \"Pokémon\"\n";
    assert_eq!(table.file(script), after);
    assert_eq!(table.file(c).lines().count(), c.lines().count());
}

#[test]
fn what_the_person_writes_can_be_wrong() {
    let font = Font::parse("'a' = D5\n'A' = BB\n'l' = E0\n'L' = C6\n's' = E7\n'S' = CD\n", "");
    let codes =
        |words: Words| -> Vec<&str> { words.tidy().wrong(&font, Base::Castellano).iter().map(|i| i.code).collect() };
    let one = |w: &str| Words { words: [(Kind::Pokemon, word(w))].into(), ..Words::default() };
    assert_eq!(codes(one("Lala")), [""; 0]);
    assert_eq!(codes(one("La{a")), ["letter"]);
    assert_eq!(codes(one("Lx")), ["letter"]);
    assert_eq!(codes(one(&"La".repeat(11))), ["long"]);
    let title = |t: &str| Words { title: Some(t.into()), ..Words::default() };
    assert_eq!(codes(title("CANDELA 2")), [""; 0]);
    assert_eq!(codes(title("Candela")), ["title"]);
    assert_eq!(codes(title("CANDELA GRANDE")), ["title"]);
    // Nothing written is nothing chosen.
    assert!(one("  ").tidy().nothing());
}

#[test]
fn the_name_of_the_game_goes_in_and_comes_out() {
    let makefile =
        "GAME ?= E\nTITLE        ?= POKEMON EMER\n\nifeq (firered, $(BUILD))\n\tTITLE \t:= POKEMON FIRE\nendif\n";
    for (game, was) in [(Game::Emerald, "POKEMON EMER"), (Game::Firered, "POKEMON FIRE")] {
        assert_eq!(title_line(makefile, game).unwrap().1, was);
        let new = titled(makefile, "CANDELA", game).unwrap();
        assert_eq!(title_line(&new, game).unwrap().1, "CANDELA");
        assert_eq!(new.matches("= POKEMON").count(), 2, "{new}");
        assert_eq!(untitled(&new), makefile);
    }
}

// ---------------------------------------------------------------- the engine's tool

fn engines() -> Option<String> {
    std::env::var("FORGE_TEST_DECOMP").ok()
}

fn compile(sources: &[&Path], to: &Path) {
    let mut tool = Command::new("g++");
    tool.args(["-std=c++11", "-O1", "-Wall", "-Wno-switch", "-Werror"]).args(sources).arg("-o").arg(to);
    let said = tool.output().unwrap();
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("forge-palabras-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("forge")).unwrap();
    dir
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(from, to).unwrap();
}

/// The whole tool of the engine, with toy texts: without a list it says the same as the one of the engine, and with it,
/// the same as if the texts had been written like that.
#[test]
fn the_tool_of_the_engine_takes_the_words() {
    let Some(root) = engines() else { return };
    let dir = folder("herramienta");
    let from = Path::new(&root).join("tools/preproc");
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(&from).unwrap().flatten() {
        let name = entry.file_name().into_string().unwrap();
        if name.ends_with(".cpp") || name.ends_with(".h") {
            copy(&entry.path(), &dir.join("suya/preproc").join(&name));
            copy(&entry.path(), &dir.join("mia/preproc").join(&name));
        }
        if name.ends_with(".cpp") {
            sources.push(name);
        }
    }
    // It includes some of the engine's headers from where it is.
    for list in ["include/config", "include/constants"] {
        for entry in std::fs::read_dir(Path::new(&root).join(list)).unwrap().flatten().filter(|e| e.path().is_file()) {
            copy(&entry.path(), &dir.join(list).join(entry.file_name()));
        }
    }
    let io = std::fs::read_to_string(from.join("io.cpp")).unwrap();
    let mine = with_words(&io).unwrap();
    assert_eq!(without_words(&mine), io);
    assert_eq!(with_words(&without_words(&mine)).unwrap(), mine);
    std::fs::write(dir.join("mia/preproc/io.cpp"), mine).unwrap();
    for which in ["suya", "mia"] {
        let paths: Vec<PathBuf> = sources.iter().map(|name| dir.join(which).join("preproc").join(name)).collect();
        compile(&paths.iter().map(PathBuf::as_path).collect::<Vec<_>>(), &dir.join(which).join("tool"));
    }
    copy(&Path::new(&root).join("charmap.txt"), &dir.join("charmap.txt"));

    let c = "const u8 gA[] = _(\"¡Un Pokémon salvaje!\\pLa Pokédex. Ve al Centro\\n\"\n    \"Pokémon.\");\nstatic const u8 sB[] = COMPOUND_STRING(\"POKéMON\");\nint Pokémon;\n";
    let c_said = "const u8 gA[] = _(\"¡Un Lumen salvaje!\\pEl Cuaderno. Ve a la Posada\"\n    \".\");\nstatic const u8 sB[] = COMPOUND_STRING(\"LUMEN\");\nint Pokémon;\n";
    let s = "\t.section .rodata\nTexto_Uno::\n\t.string \"¿Una Poké\\n\"\n\t.string \"Ball roja, {PLAYER}?$\"\n\n\t.string \"PC$\"\n";
    let s_said = "\t.section .rodata\nTexto_Uno::\n\t.string \"¿Una Lucerna\"\n\t.string \"\\nroja, {PLAYER}?$\"\n\n\t.string \"PC$\"\n";
    let run = |which: &str, name: &str, text: &str| {
        std::fs::write(dir.join(name), text).unwrap();
        let mut tool = Command::new(dir.join(which).join("tool"));
        let out = tool.args([name, "charmap.txt"]).current_dir(&dir).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    };
    for (name, text, said) in [("a.c", c, c_said), ("a.s", s, s_said)] {
        let _ = std::fs::remove_file(dir.join(LIST));
        assert_eq!(run("mia", name, text), run("suya", name, text), "sin lista, la de siempre");
        // The Spanish words, whatever the engine: it is the tool that is being tried.
        let entries = list::entries(&candela(), Base::Castellano, Game::Emerald);
        std::fs::write(dir.join(LIST), listed(&candela(), &entries).unwrap()).unwrap();
        assert_eq!(run("mia", name, text), run("suya", name, said), "con lista, como si se hubiera escrito así");
        assert_ne!(run("mia", name, text), run("suya", name, text));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A copy of what the words change and look at of the engine.
fn engine(source: &Path, name: &str) -> PathBuf {
    let dir = folder(name);
    let root = source.to_string_lossy();
    let f = Files::new(&Host::Native, &root, "words_file");
    let mut rels = spoken(&f).unwrap();
    rels.extend(WRITTEN.map(str::to_string));
    rels.extend([Game::Emerald, Game::Firered].into_iter().flat_map(|game| boxes(&f, game)).map(|b| b.0));
    let more = [CLASSES, "data/maps/map_groups.json", TOOL, MAKEFILE, "charmap.txt", "src/fonts.c"];
    rels.extend(more.map(str::to_string));
    rels.iter().filter(|rel| source.join(rel).exists()).for_each(|rel| copy(&source.join(rel), &dir.join(rel)));
    for entry in std::fs::read_dir(source.join("graphics/fonts")).unwrap().flatten().filter(|e| e.path().is_file()) {
        copy(&entry.path(), &dir.join("graphics/fonts").join(entry.file_name()));
    }
    dir
}

fn project(root: &str, game: Game) -> Project {
    let engine = if is_spanish(root) { Base::Castellano.engine() } else { Base::Ingles.engine() };
    let base = engine.base();
    let manifest = crate::project::Manifest { format: 1, name: "Candela".into(), game, engine };
    Project { root: root.to_string(), base, manifest, finished: 0, unfinished: None }
}

/// Kept, the game made ready, taken off: the engine is left as it was.
#[test]
fn the_engine_is_left_as_it_was() {
    let Some(root) = engines() else { return };
    let source = Path::new(&root);
    let dir = engine(source, "proyecto");
    let (host, here) = (Host::Native, dir.to_string_lossy().into_owned());
    let was = |rel: &str| std::fs::read(source.join(rel)).unwrap();
    let is = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
    for game in [Game::Emerald, Game::Firered] {
        let project = project(&here, game);
        assert!(!sync(&host, &project).unwrap());
        assert!([TOOL, MAKEFILE].iter().all(|rel| was(rel) == is(rel)), "sin palabras, el juego de siempre");
        assert_eq!(stale(&host, &here).unwrap(), None);
        assert!(view(&host, &project).unwrap().available);

        // Something wrong keeps nothing.
        let long = Words { words: [(Kind::Ball, word("Lucernita Mágica"))].into(), ..Words::default() };
        assert_eq!(save(&host, &project, long).unwrap_err().code, "words_boxed");
        assert!([TOOL, MAKEFILE].iter().all(|rel| was(rel) == is(rel)) && !dir.join(FILE).exists());

        let look = save(&host, &project, candela()).unwrap();
        assert!(look.samples.len() > 3 && look.wrapped > 0, "{look:?}");
        assert!(is(MAKEFILE) != was(MAKEFILE) && is(TOOL) != was(TOOL));
        let list = is(LIST);
        let date = |rel: &str| std::fs::metadata(dir.join(rel)).unwrap().modified().unwrap();
        let before = date(LIST);
        assert!(sync(&host, &project).unwrap());
        assert_eq!((is(LIST), date(LIST)), (list.clone(), before), "preparar otra vez no cambia nada");
        // One that has been lost, or was made for other words, is made again.
        std::fs::write(dir.join(LIST), "# otra\nA\tB\n").unwrap();
        sync(&host, &project).unwrap();
        assert_eq!(is(LIST), list);

        // The files that say the words, and nobody else's, are made again; and only once.
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let toy = dir.join("src/nada.c");
        std::fs::write(&toy, "int nada;\n").unwrap();
        let made = "src/data/region_map/region_map_entries.h";
        std::fs::create_dir_all(dir.join(made).parent().unwrap()).unwrap();
        std::fs::write(
            dir.join(made),
            [b"//\n// DO NOT MODIFY THIS FILE!\n//\n".to_vec(), is("src/strings.c")].concat(),
        )
        .unwrap();
        let [needs, joined] = [format!("{NEEDS_OTHERS}.c"), format!("build/emerald/{NEEDS_OTHERS}.o")];
        std::fs::write(dir.join(&needs), is("src/strings.c")).unwrap();
        std::fs::create_dir_all(dir.join("build/emerald/src")).unwrap();
        std::fs::write(dir.join(&joined), "x").unwrap();
        for rel in ["src/nada.c", "src/strings.c", made, &needs] {
            std::fs::File::options().write(true).open(dir.join(rel)).unwrap().set_modified(old).unwrap();
        }
        std::fs::write(dir.join("pokeemerald.elf"), "x").unwrap();
        let run = stale(&host, &here).unwrap().unwrap();
        assert!(Command::new("sh").args(["-c", &run]).current_dir(&dir).status().unwrap().success());
        assert_eq!((date("src/nada.c"), date("src/strings.c") > old), (old, true));
        // What is made from another file is made again when that one says so: with a new date, it would never be.
        assert_eq!(date(made), old);
        // And the one that needs others that `make` writes is compiled again without a new date.
        assert_eq!((date(&needs), dir.join(&joined).exists()), (old, false));
        assert!(!dir.join("pokeemerald.elf").exists());
        assert_eq!(stale(&host, &here).unwrap(), None);

        save(&host, &project, Words::default()).unwrap();
        assert!([TOOL, MAKEFILE].iter().all(|rel| was(rel) == is(rel)));
        assert!(!dir.join(LIST).exists() && !dir.join(FILE).exists());
        let run = stale(&host, &here).unwrap().unwrap();
        assert!(Command::new("sh").args(["-c", &run]).current_dir(&dir).status().unwrap().success());
        assert_eq!(stale(&host, &here).unwrap(), None);
        assert!(!dir.join(MADE).exists() && !dir.join(NAMED).exists());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The code Forge puts in the tool, on its own, over every text of the engine: it says the same as what is done here.
#[test]
fn the_tool_and_this_say_the_same_of_every_text_of_the_engine() {
    let Some(root) = engines() else { return };
    let base = if is_spanish(&root) { Base::Castellano } else { Base::Ingles };
    let dir = folder("igual");
    let main = "int main(int n, char **v) { for (int i = 1; i < n; i++) { FILE *f = fopen(v[i], \"rb\"); std::string s; char b[65536]; size_t c;\nwhile ((c = fread(b, 1, sizeof b, f)) != 0) s.append(b, c);\nfclose(f); char *m = (char *)malloc(s.length() + 1); memcpy(m, s.c_str(), s.length() + 1); long z = s.length();\nm = forge::Said(m, &z); fwrite(m, 1, z, stdout); fputc(0, stdout); free(m); } }\n";
    let source = format!("#include <cstdio>\n#include <cstdlib>\n#include <cstring>\n#include <string>\n{CODE}{main}");
    std::fs::write(dir.join("solo.cpp"), source).unwrap();
    compile(&[&dir.join("solo.cpp")], &dir.join("solo"));

    let f = Files::new(&Host::Native, &root, "words_file");
    // Two boxes, one inside the other, and what goes around a word, for the two to disagree on.
    let toy = ["Mira: Los Pokémon de Hoenn.", "Los Pokémon\\nde Hoenn.\\pLos Pokémon de Hoenn."];
    let (mut entries, look) = read(&f, &candela(), base, Game::Emerald).unwrap();
    assert!(look.issues.is_empty(), "{:?}", look.issues);
    entries.insert(0, Entry::new("Los Pokémon de Hoenn.", "Los Lumen de\\nCandela."));
    std::fs::write(dir.join(LIST), listed(&candela(), &entries).unwrap()).unwrap();
    let table = Table::new(&entries);
    std::fs::write(dir.join("juguete"), toy.map(|t| format!("\t.string \"{t}$\"\n")).join("\nT:\n")).unwrap();
    let out = Command::new(dir.join("solo")).arg("juguete").current_dir(&dir).output().unwrap();
    let said = toy.map(|t| format!("\t.string \"{}$\"\n", table.say(t))).join("\nT:\n") + "\0";
    assert_eq!(String::from_utf8(out.stdout).unwrap(), said);
    assert!(said.contains("de\\nCandela.\\pLos Lumen de\\nCandela.$"), "{said}");
    let mut rels = spoken(&f).unwrap();
    rels.extend(WRITTEN.map(str::to_string));
    rels.extend(["src/data/items.h", "src/battle_main.c", "src/data/moves_info.h"].map(str::to_string));
    rels.retain(|rel| Path::new(&root).join(rel).exists());
    let (mut changed, mut left) = (0, Vec::new());
    // As the tool gets them: the names of the items inside `_()`, and only the letters between two lines with `#`.
    let ready = |rel: &str| {
        let source = std::fs::read_to_string(Path::new(&root).join(rel)).unwrap();
        if !rel.ends_with(".h") && !rel.ends_with(".c") {
            return source;
        }
        let source = source.replace("ITEM_NAME(\"", "_(\"").replace("ITEM_PLURAL_NAME(\"", "_(\"");
        source.lines().filter(|l| !l.trim_start().starts_with('#')).map(|l| format!("{l}\n")).collect()
    };
    for some in rels.chunks(100) {
        let sources: Vec<String> = some.iter().map(|rel| ready(rel)).collect();
        for (n, source) in sources.iter().enumerate() {
            std::fs::write(dir.join(n.to_string()), source).unwrap();
        }
        let names = (0..some.len()).map(|n| n.to_string());
        let out = Command::new(dir.join("solo")).args(names).current_dir(&dir).output().unwrap();
        assert!(out.status.success());
        let said = String::from_utf8(out.stdout).unwrap();
        for ((rel, source), tool) in some.iter().zip(&sources).zip(said.split('\0')) {
            let here = table.file(source);
            assert!(here == tool, "{rel}: no dicen lo mismo");
            assert_eq!(here.lines().count(), source.lines().count(), "{rel}: ninguna línea se mueve");
            changed += (here != *source) as usize;
            for text in texts(&here, !rel.ends_with(".h") && !rel.ends_with(".c")) {
                if ["Poké", "POKé", "Entrenador", "{PKMN}", "entrenador"].iter().any(|w| text.contains(w)) {
                    left.push(format!("{rel}: {text}"));
                }
            }
        }
    }
    // Nothing of the old world is left in what is read: neither here nor in the words nobody thought of.
    let still = |t: &String| {
        !["NAV", "Nav", "nav", "BLOCK"]
            .iter()
            .any(|w| t.contains(&format!("Poké{w}")) || t.contains(&format!("POKé{w}")))
    };
    left.retain(still);
    assert!(changed > 300, "{changed}");
    println!(
        "{changed} archivos cambian; {} líneas de la lista; {} cajas partidas de nuevo; {} textos más largos",
        entries.len(),
        look.wrapped,
        look.longer
    );
    println!("más cortos: {:?}", look.shortened);
    println!("quedan {}: {:#?}", left.len(), &left[..left.len().min(40)]);
    if base == Base::Castellano {
        // Of the two ways of writing the same thing between two lines with `#`, the second one has no `_(` here.
        left.retain(|t| !t.starts_with("src/data/"));
        assert!(left.is_empty(), "{left:#?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

fn is_spanish(root: &str) -> bool {
    std::fs::read_to_string(Path::new(root).join("src/battle_main.c")).unwrap().contains("Montañero")
}

#[test]
fn the_name_of_a_line() {
    for (line, before, name) in [
        ("        .name = _(\"Fuego\"),", ".name = ", Some("Fuego")),
        ("    [SPECIES_MEW].speciesName = _(\"Mew\"),", ".speciesName = ", Some("Mew")),
        // What is said after it is not the name.
        (".name = _(\"Marnga\"), // \"Maranga\" is too long", ".name = ", Some("Marnga")),
        ("Name: MAY & \"JO\"", IN_PARTY, Some("MAY & \"JO\"")),
        ("\"name\": \"VILLA RAÍZ\",", "\"name\": ", Some("VILLA RAÍZ")),
        (".name = gQuestionMarksItemName,", ".name = ", None),
        ("// .name = _(\"Fuego\"),", ".name = ", None),
        ("#define TEAM {.name = _(\"Ana\")}", ".name = ", None),
    ] {
        assert_eq!(name_in(line, before), name, "{line}");
    }
    assert_eq!(letters("{PKMN} Azul"), 7);
    // Somebody with a name in each language says them all in one line.
    let all = "        .name = {_(\"サダヒロ\"), _(\"Alann\"), _(\"Teo\")},";
    assert_eq!(names_in(all, SEVERAL), ["サダヒロ", "Alann", "Teo"]);
    assert_eq!(names_in(".name = _(\"Ana\"),", ".name = "), ["Ana"]);
    assert!(names_in(".name = _(\"Ana\"),", SEVERAL).is_empty());
}

/// With `FORGE_TEST_DECOMP`: the engine has room for as many letters as it is said here, and no name that it keeps in a
/// box goes unseen.
#[test]
fn the_boxes_are_the_ones_of_the_engine() {
    let Some(root) = engines() else { return };
    let read = |rel: &str| std::fs::read_to_string(Path::new(&root).join(rel)).unwrap();
    let mut defs = crate::cpre::Defs::default();
    for rel in ["include/constants/global.h", "include/global.berry.h"] {
        defs.read(&read(rel));
    }
    // How long the field is, or the variable if it is of nobody. The last letter of all is the one that ends it.
    let room = |rel: &str, of: &str, field: &str| {
        let source = read(rel);
        let at = source.find(&format!("{of}\n")).or(source.find(&format!("{of} {{"))).unwrap_or(0);
        let size = source[at..].split_once(&format!(" {field}[")).unwrap_or_else(|| panic!("{of} {field}")).1;
        let line = size.lines().next().unwrap().split([';', '=']).next().unwrap().trim();
        let size = line.strip_suffix(']').unwrap().rsplit("][").next().unwrap();
        usize::try_from(defs.number(size).unwrap_or_else(|| panic!("{of} {field} {size}"))).unwrap() - 1
    };
    let pokemon = ("include/pokemon.h", "struct SpeciesInfo");
    let trainer = ("include/data.h", "struct Trainer", "trainerName");
    let frontier = ("include/battle_frontier.h", "struct BattleFrontierTrainer", "trainerName");
    let rival = ("include/global.h", "struct BattleTowerPokemon", "nickname");
    let contest = ("include/contest.h", "struct ContestPokemon");
    for (rel, before, (header, of, field)) in [
        ("src/data/pokemon/species_info/*.h", ".speciesName = ", (pokemon.0, pokemon.1, "speciesName")),
        ("src/data/pokemon/forge_species_info.h", ".speciesName = ", (pokemon.0, pokemon.1, "speciesName")),
        ("src/data/pokemon/species_info/*.h", ".categoryName = ", (pokemon.0, pokemon.1, "categoryName")),
        ("src/data/pokemon/species_info.h", ".categoryName = ", (pokemon.0, pokemon.1, "categoryName")),
        ("src/data/pokemon/forge_species_info.h", ".categoryName = ", (pokemon.0, pokemon.1, "categoryName")),
        ("src/data/decoration/header.h", ".name = ", ("include/decoration.h", "struct Decoration", "name")),
        ("src/data/types_info.h", ".name = ", ("include/data.h", "struct TypeInfo", "name")),
        ("src/data/types_info.h", ".generic = ", ("include/data.h", "struct TypeInfo", "generic")),
        ("src/data/abilities.h", ".name = ", ("include/pokemon.h", "struct AbilityInfo", "name")),
        ("src/berry.c", ".name = ", ("include/global.berry.h", "struct Berry", "name")),
        (
            "src/data/battle_environment.h",
            ".name = ",
            ("include/battle_environment.h", "struct BattleEnvironment", "name"),
        ),
        (
            "src/data/region_map/region_map_sections.json",
            "\"name\": ",
            ("include/region_map.h", "struct RegionMap", "mapSecName"),
        ),
        ("src/data/trainers.party", IN_PARTY, trainer),
        ("src/data/trainers_frlg.party", IN_PARTY, trainer),
        ("src/data/battle_partners.party", IN_PARTY, trainer),
        ("src/data/debug_trainers.party", IN_PARTY, trainer),
        (
            "src/data/battle_frontier/trainer_hill.h",
            ".name = ",
            ("include/trainer_hill.h", "struct TrainerHillTrainer", "name"),
        ),
        ("src/data/battle_frontier/trainer_hill.h", ".nickname = ", rival),
        (
            "src/data/battle_frontier/apprentice.h",
            SEVERAL,
            ("include/apprentice.h", "struct ApprenticeTrainer", "name"),
        ),
        ("src/data/battle_frontier/battle_frontier_trainers.h", ".trainerName = ", frontier),
        ("src/data/battle_frontier/battle_tent.h", ".trainerName = ", frontier),
        ("src/data/contest_opponents.h", ".trainerName = ", (contest.0, contest.1, "trainerName")),
        ("src/data/contest_opponents.h", ".nickname = ", (contest.0, contest.1, "nickname")),
        ("src/data/contest_opponents.h", ".monName = ", ("include/global.h", "struct ContestWinner", "monName")),
        ("src/data/trade.h", ".otName = ", ("src/trade.c", "struct InGameTrade", "otName")),
        ("src/data/trade.h", ".nickname = ", ("src/trade.c", "struct InGameTrade", "nickname")),
        ("src/trainer_tower_sets.c", ".name = ", ("include/trainer_tower.h", "struct TrainerTowerTrainer", "name")),
        ("src/trainer_tower_sets.c", ".nickname = ", rival),
        ("src/strings.c", "const u8 gText_Pokemon[", ("src/strings.c", "", "gText_Pokemon")),
        ("src/strings.c", "const u8 gText_EggNickname[", ("src/strings.c", "", "gText_EggNickname")),
        ("src/battle_controller_player.c", "u8 cat_desc[", ("src/battle_controller_player.c", "", "cat_desc")),
        ("src/battle_controller_player.c", "u8 pwr_desc[", ("src/battle_controller_player.c", "", "pwr_desc")),
        ("src/battle_controller_player.c", "u8 acc_desc[", ("src/battle_controller_player.c", "", "acc_desc")),
        ("src/field_weather.c", "[WEATHER_", ("src/field_weather.c", "", "sWeatherNames")),
    ] {
        let most = BOXES.iter().find(|b| (b.0, b.3) == (rel, before)).map(|b| b.2);
        assert_eq!(most, Some(room(header, of, field)), "{rel} {before}");
    }
    assert_eq!(room("include/data.h", "struct TrainerClass", "name"), CLASS_NAME);

    // Every field with a name of its own, and not where to find it, is one of those.
    let f = Files::new(&Host::Native, &root, "words_file");
    let known: Vec<_> = [Game::Emerald, Game::Firered].into_iter().flat_map(|game| boxes(&f, game)).collect();
    let mut unseen = BTreeSet::new();
    let mut folders = vec![Path::new(&root).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            if !path.extension().is_some_and(|e| e == "c" || e == "h") {
                continue;
            }
            let source = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
            // What `make` writes comes from the others.
            if source.contains(GENERATED) {
                continue;
            }
            let rel = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            for line in source.lines().map(str::trim) {
                let Some((field, _)) = line.split_once("_(\"").filter(|(f, _)| f.starts_with('.')) else { continue };
                // The Japanese ones have no word of these.
                let letter = |c: char| c.is_alphabetic() && c <= 'ÿ';
                let said = names_in(line, field).into_iter().any(|n| n.chars().any(letter));
                if said && !known.iter().any(|b| b.0 == rel && b.3 == field) {
                    unseen.insert(format!("{rel} {field}"));
                }
            }
        }
    }
    assert!(unseen.is_empty(), "{unseen:?}");
}

/// With `FORGE_TEST_DECOMP`: every name of the engine that is in a box of a fixed size is looked at. One of each kind,
/// called something with one more letter than there is room for, does not fit; with that one less, it does.
#[test]
fn every_name_in_a_box_is_looked_at() {
    let Some(root) = engines() else { return };
    let f = Files::new(&Host::Native, &root, "words_file");
    let mut all = boxes(&f, Game::Emerald);
    all.extend(boxes(&f, Game::Firered).into_iter().filter(|b| b.0 == crate::trainers::party_file(Game::Firered)));
    let there: Vec<_> = all.iter().filter(|b| Path::new(&root).join(&b.0).exists()).collect();
    // Everything but the two files of Forge's own, that a project has when it needs them.
    let folders = BOXES.iter().filter(|b| b.0.ends_with("*.h")).count();
    assert!(there.len() > BOXES.len() - folders - 4 + 2 * 9, "{} of {}", there.len(), all.len());
    for (rel, code, most, before) in there {
        let source = std::fs::read_to_string(Path::new(&root).join(rel)).unwrap();
        let names: Vec<&str> = source.lines().flat_map(|l| names_in(l, before)).collect();
        let plain = |also: &str| {
            let letter = |c: char| (c.is_alphanumeric() && c <= 'ÿ') || also.contains(c);
            let is = |n: &&&str| n.chars().count() > 2 && n.chars().all(letter);
            names.iter().find(is)
        };
        // Of the files of the Pokémon, the one for the rest of them has no names.
        let Some(own) = plain("").or_else(|| plain(" ")) else {
            assert!(rel.starts_with("src/data/pokemon/species_info/") || names.len() == 1, "{rel} {names:?}");
            continue;
        };
        let said = |n: usize| {
            let entries = [Entry::new(*own, "A".repeat(n))];
            boxed(&f, &Table::new(&entries), &all).unwrap()
        };
        let detail = format!("{own} → {} ({}/{most})", "A".repeat(most + 1), most + 1);
        assert!(said(most + 1).contains(&Issue { kind: None, code, detail }), "{rel} {before}{own}");
        // In another of the boxes it may not.
        let (fits, here) = (said(*most), format!("({}/{most})", most));
        assert!(!fits.iter().any(|i| i.code == *code && i.detail.ends_with(&here)), "{rel} {fits:?}");
    }
    // As the person says it.
    let said = |game: Game, from: &str, to: &str| {
        let words = Words { others: vec![Swap { from: from.into(), to: to.into() }], ..Words::default() };
        let look = look(&Host::Native, &project(&root, game), words).unwrap();
        (look.right().err().map(|e| e.code), look.issues)
    };
    let other = |from: &str, to: &str| said(Game::Emerald, from, to);
    let [fire, norman, overgrow, wigglytuff, alann] = match is_spanish(&root) {
        true => ["Fuego", "Norman", "Espesura", "Wigglytuff", "Alann"],
        false => ["Fire", "NORMAN", "Overgrow", "WIGGLYTUFF", "ALANN"],
    };
    for (from, to, code, size) in [
        (fire, "Llamarada", "type", "9/8"),
        (norman, "Don Norberto", "person", "12/10"),
        (overgrow, "Fuerza Verde Total", "ability", "18/16"),
        ("Slowpoke", "Criatura Lenta", "species", "14/12"),
        // It fits in its name, and not in the one that somebody in a tower has given it.
        (wigglytuff, "Globo Rosado", "species", "12/10"),
        (alann, "Don Alano", "person", "9/7"),
    ] {
        let (error, issues) = other(from, to);
        let detail = format!("{from} → {to} ({size})");
        assert!(error == Some("words_boxed") && issues.contains(&Issue { kind: None, code, detail }), "{issues:?}");
    }
    assert_eq!(other("Slowpoke", "Lentísimo"), (None, Vec::new()));
    // Who is only in the other game is not in this one: there is nothing to say of them.
    let party = |game| std::fs::read_to_string(Path::new(&root).join(crate::trainers::party_file(game))).unwrap();
    let kanto = if is_spanish(&root) { "Brock" } else { "BROCK" };
    assert!(party(Game::Firered).contains(&format!("Name: {kanto}\n")) && !party(Game::Emerald).contains(kanto));
    let long = "Don Roque Piedra";
    assert_eq!(said(Game::Emerald, kanto, long).0, None);
    let detail = format!("{kanto} → {long} (16/10)");
    assert_eq!(said(Game::Firered, kanto, long).1, [Issue { kind: None, code: "person", detail }]);
}

/// With `FORGE_TEST_DECOMP`: what Forge writes for somebody to say fits in its box with the new words, each time the game
/// is made, and it is seen like that while it is being typed.
#[test]
fn what_is_said_in_the_scenes_fits_too() {
    let Some(root) = engines() else { return };
    let dir = engine(Path::new(&root), "dicho");
    let (host, here) = (Host::Native, dir.to_string_lossy().into_owned());
    let project = project(&here, Game::Emerald);
    save(&host, &project, candela()).unwrap();
    let list = || std::fs::read_to_string(dir.join(LIST)).unwrap();
    let before = list();
    let scenes = dir.join(crate::scene::SCRIPT_FILE);
    std::fs::create_dir_all(scenes.parent().unwrap()).unwrap();
    let write = |text: &str| std::fs::write(&scenes, format!("Forge_T1:\n\t.string \"{text}$\"\n")).unwrap();
    let text = "Bienvenido a Hoenn, la mejor de todas\\nlas tierras para quien quiere a los Pokémon.\\pAdiós.";
    write(text);
    sync(&host, &project).unwrap();
    let now = list();
    let entries: Vec<Entry> = now.lines().skip(1).filter_map(Entry::read).collect();
    let said = Table::new(&entries).say(text);
    let font = Font::load(&host, &here).unwrap();
    assert!(said.contains("Candela") && said.ends_with("\\pAdiós."), "{said}");
    let plain = Table::new(&before.lines().skip(1).filter_map(Entry::read).collect::<Vec<_>>()).say(text);
    let widest = |s: &str| s.split("\\p").flat_map(lines).map(|l| width(&font, l)).max().unwrap();
    assert!(widest(&plain) > BOX && widest(&said) <= BOX, "{plain} {said}");
    assert_eq!(speaker(&host, &here).unwrap()(&font, text), said);
    sync(&host, &project).unwrap();
    assert_eq!(list(), now);
    // It goes with what was said.
    write("Hola.");
    sync(&host, &project).unwrap();
    assert_eq!(list(), before);
    // The files that have it are new already: nothing else is made again.
    let run = |command: Option<String>| {
        command.map(|c| assert!(Command::new("sh").args(["-c", &c]).current_dir(&dir).status().unwrap().success()))
    };
    run(stale(&host, &here).unwrap());
    write(text);
    sync(&host, &project).unwrap();
    let again = stale(&host, &here).unwrap().unwrap();
    assert!(!again.contains("grep") && again.contains(MADE), "{again}");
    run(Some(again));

    // One inside the other: each one is cut where it goes.
    let (short, long) = ("Los Pokémon de Hoenn viven en paz.", "Mira: Los Pokémon de Hoenn viven en\\npaz.");
    std::fs::write(&scenes, format!("A:\n\t.string \"{short}$\"\n\nB:\n\t.string \"{long}$\"\n")).unwrap();
    sync(&host, &project).unwrap();
    let said = |text: &str| {
        let entries: Vec<Entry> = list().lines().skip(1).filter_map(Entry::read).collect();
        Table::new(&entries).say(text)
    };
    for text in [short, long] {
        assert!(widest(&said(text)) <= BOX, "{}", said(text));
        assert_eq!(speaker(&host, &here).unwrap()(&font, text), said(text));
    }

    // What there is no room for is told, wherever it is said, and while it is being typed.
    let most = "Los Pokémon de Hoenn quieren a los Pokémon de Hoenn y a mí. ".repeat(14);
    let is_long = |e: Result<()>| assert_eq!(e.unwrap_err().code, "words_message");
    write(&most);
    is_long(sync(&host, &project).map(drop));
    // When the words are chosen, what counts is what is typed now, not what the game was last made with.
    let map = "LittlerootTown";
    let says = |text: &str| {
        let scene = serde_json::json!([{ "type": "say", "text": text }]);
        let person =
            serde_json::json!({ "id": "ana", "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 1, "y": 1, "scene": scene });
        let scenes = serde_json::from_value(serde_json::json!({ "npcs": [person] })).unwrap();
        crate::scene::save_map(&host, &here, map, &scenes).unwrap();
        look(&host, &project, candela()).unwrap().issues.into_iter().map(|i| i.code).collect::<Vec<_>>()
    };
    assert_eq!((says(&most), says("Hola.")), (vec!["speech"], vec![]));
    let seen = |text: &str| crate::scene::preview_in(&host, &here, text).unwrap();
    let (long, fits) = (seen(&most), seen("Hola, {JUGADOR}."));
    assert!(long.bytes > long.max_bytes && long.max_bytes == MESSAGE, "{long:?}");
    assert_eq!((fits.bytes, fits.max_bytes), (6 + 7 + 1 + 1, crate::scene::MAX_MESSAGE_BYTES));
    // With shorter words, what is typed is still what counts.
    let typed = seen(&"Un Centro Pokémon. ".repeat(48));
    assert!(typed.bytes > 900 && typed.max_bytes == 900, "{typed:?}");
    write("Hola.");
    sync(&host, &project).unwrap();

    // The speech at the beginning, and what of it is kept with the menus.
    for (rel, before, after) in [
        (crate::newgame::speech_file(Game::Emerald), "\\p", format!("{most}\\p")),
        (crate::newgame::WORDS_FILE, "gText_ThisIsAPokemon[] = _(\"", format!("gText_ThisIsAPokemon[] = _(\"{most}")),
    ] {
        let was = std::fs::read_to_string(dir.join(rel)).unwrap();
        std::fs::write(dir.join(rel), was.replacen(before, &after, 1)).unwrap();
        is_long(sync(&host, &project).map(drop));
        std::fs::write(dir.join(rel), was).unwrap();
    }
    let was = std::fs::read_to_string(dir.join(crate::newgame::WORDS_FILE)).unwrap();
    let line = crate::newgame::said_apart(Game::Emerald, &was).remove(0);
    let new = "Este Pokémon de Hoenn es un Pokémon\\nde Hoenn.{PAUSE 96}\\p";
    std::fs::write(dir.join(crate::newgame::WORDS_FILE), was.replace(&line, new)).unwrap();
    sync(&host, &project).unwrap();
    assert!(widest(&said(new)) <= BOX && said(new).ends_with("{PAUSE 96}\\p"), "{}", said(new));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: every file whose texts are others with other words is made again.
#[test]
fn what_says_another_thing_is_made_again() {
    let Some(root) = engines() else { return };
    let dir = engine(Path::new(&root), "otra-vez");
    let (host, here) = (Host::Native, dir.to_string_lossy().into_owned());
    let project = project(&here, Game::Emerald);
    let of = |words: &[(Kind, &str)]| Words {
        words: words.iter().map(|(kind, one)| (*kind, word(one))).collect(),
        ..Words::default()
    };
    let swap = Words { others: vec![Swap { from: "Devon".into(), to: "Faro".into() }], ..of(&[(Kind::Gym, "Sala")]) };
    let mut files = Vec::new();
    let mut folders = vec![dir.join("src"), dir.join("data")];
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()) {
            match path.is_dir() {
                true => folders.push(path),
                false => files.push(path),
            }
        }
    }
    let table = |rel: &str| -> Vec<Entry> {
        let list = std::fs::read_to_string(dir.join(rel)).unwrap_or_default();
        list.lines().skip(1).filter_map(Entry::read).collect()
    };
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    for words in [
        of(&[(Kind::Pokemon, "Criatura")]),
        of(&[(Kind::Pokemon, "Farol"), (Kind::Bag, "Zurrón")]),
        of(&[(Kind::Pokemon, "Farol"), (Kind::Bag, "Cesta"), (Kind::Center, "Posada")]),
        swap,
        of(&[(Kind::Ball, "Luz"), (Kind::Trainer, "Guía"), (Kind::Pokeblock, "Baya")]),
        candela(),
        Words::default(),
    ] {
        save(&host, &project, words.clone()).unwrap();
        for file in &files {
            std::fs::File::options().write(true).open(file).unwrap().set_modified(old).unwrap();
        }
        let (before, now) = (table(MADE), table(LIST));
        let run = stale(&host, &here).unwrap().unwrap();
        assert!(Command::new("sh").args(["-c", &run]).current_dir(&dir).status().unwrap().success());
        let (before, now) = (Table::new(&before), Table::new(&now));
        let (mut changed, mut made) = (0, 0);
        for file in &files {
            let Ok(source) = std::fs::read_to_string(file) else { continue };
            let new = std::fs::metadata(file).unwrap().modified().unwrap() > old;
            let other = before.file(&source) != now.file(&source);
            assert!(new || !other, "{}: {words:?}", file.display());
            (changed, made) = (changed + other as usize, made + new as usize);
        }
        println!("{changed} archivos dicen otra cosa y se rehacen {made}: {:?}", words.words.keys());
        assert!(changed > 20, "{changed}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: what the person names after changing the words fits too when the game is made: a kind of
/// trainer gets a shorter name, and the rest is told.
#[test]
fn the_names_of_after_the_words_fit_too() {
    let Some(root) = engines() else { return };
    let source = Path::new(&root);
    let dir = engine(source, "despues");
    for rel in ["include/constants/trainers.h", "src/pokemon.c"] {
        copy(&source.join(rel), &dir.join(rel));
    }
    let (host, here) = (Host::Native, dir.to_string_lossy().into_owned());
    let project = project(&here, Game::Emerald);
    save(&host, &project, Words { words: [(Kind::Pokemon, word("Criatura"))].into(), ..Words::default() }).unwrap();
    let list = || std::fs::read_to_string(dir.join(LIST)).unwrap();
    let before = list();

    let class = crate::classes::Class { name: "Guía Pokémon".into(), ..Default::default() };
    let class = crate::classes::save(&host, &here, class).unwrap();
    crate::classes::sync(&host, &here).unwrap();
    sync(&host, &project).unwrap();
    let now = list();
    assert!(!before.contains("Guía Pokémon") && now.contains("\nGuía Pokémon\tCriatura\n"), "{now}");
    // Once: the next time there is nothing to say.
    sync(&host, &project).unwrap();
    assert_eq!(list(), now);

    // Called something else, or gone, it is not said shorter anywhere any more.
    let renamed = crate::classes::Class { name: "Guía Azul".into(), ..class.clone() };
    crate::classes::save(&host, &here, renamed).unwrap();
    crate::classes::sync(&host, &here).unwrap();
    sync(&host, &project).unwrap();
    assert_eq!(list(), before);
    let class = crate::classes::save(&host, &here, class).unwrap();
    crate::classes::sync(&host, &here).unwrap();
    sync(&host, &project).unwrap();
    assert_eq!(list(), now);

    // One of the person's own Pokémon has nowhere to be cut.
    let own = "    [SPECIES_FORGE_A] =\n    {\n        .speciesName = _(\"Pokémon Azul\"),\n    },\n";
    std::fs::write(dir.join("src/data/pokemon/forge_species_info.h"), own).unwrap();
    let e = sync(&host, &project).unwrap_err();
    assert_eq!((e.code, e.detail.as_str()), ("words_boxed", "Pokémon Azul → Criatura Azul (13/12)"));
    std::fs::remove_file(dir.join("src/data/pokemon/forge_species_info.h")).unwrap();
    sync(&host, &project).unwrap();
    assert_eq!(list(), now);

    // A kind that is called just as one of the words: a shorter one there would be shorter in every text.
    crate::classes::save(&host, &here, crate::classes::Class { name: "Hoenn".into(), ..class }).unwrap();
    crate::classes::sync(&host, &here).unwrap();
    let far = Words { words: [(Kind::Region, word("Valle de Candela"))].into(), ..Words::default() };
    let look = look(&host, &project, far.clone()).unwrap();
    let told: Vec<(&str, &str)> = look.issues.iter().map(|i| (i.code, i.detail.as_str())).collect();
    assert!(told.contains(&("class", "Hoenn → Valle de Candela (16/12)")), "{told:?}");
    assert_eq!(save(&host, &project, far).unwrap_err().code, "words_boxed");
    std::fs::remove_dir_all(&dir).unwrap();
}
