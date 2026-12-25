//! What the game has of a movie: a file of data for each scene, as the console wants it, and the code that puts it on
//! the screen (`cine.c`), with the list of what is where.

use super::{After, Crossing, Motion, Movie, Scene, Shot, INTRO, NO_WORDS_ARROW};
use crate::project::Game;

/// What puts a movie on the screen: always the same.
const CODE: &str = include_str!("cine.c");
/// Where the data goes, and its name in the code.
pub(super) const DATA: &str = "graphics/forge/pelicula";
/// Colours there are in all, for the pictures and the words.
const COLOURS: usize = 256;
/// Places of the list of colours before the ones of the words.
const WORDS_COLOURS: usize = 14 * 16;

/// Data of a scene, whole words of 32 bits each.
#[derive(Default)]
struct Data(Vec<u8>);

impl Data {
    /// Adds something. Returns the word it starts at.
    fn put(&mut self, bytes: impl IntoIterator<Item = u8>) -> usize {
        let at = self.0.len() / 4;
        self.0.extend(bytes);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
        at
    }

    fn numbers(&mut self, numbers: impl IntoIterator<Item = u16>) -> usize {
        self.put(numbers.into_iter().flat_map(u16::to_le_bytes))
    }
}

/// A colour of 5 bits a channel the way the console has it.
fn colour([r, g, b]: [u8; 3]) -> u16 {
    u16::from(r) | u16::from(g) << 5 | u16::from(b) << 10
}

/// The word where each thing of a scene starts.
struct Places {
    colours: usize,
    blocks: Vec<usize>,
    maps: Vec<usize>,
    /// The map and the squares.
    words: Option<(usize, usize)>,
    /// The colours and the squares.
    figure: Option<(usize, usize)>,
}

impl Shot {
    /// The data of the scene, and what is where.
    fn packed(&self) -> (Vec<u8>, Places) {
        let mut data = Data::default();
        let mut list = [[0u8; 3]; COLOURS];
        list[..self.painted.colours.len()].copy_from_slice(&self.painted.colours);
        if let Some(words) = &self.words {
            list[WORDS_COLOURS..].copy_from_slice(&words.colours);
        }
        let places = Places {
            colours: data.numbers(list.map(colour)),
            maps: self.painted.views.iter().map(|(_, map)| data.numbers(map.iter().copied())).collect(),
            blocks: self.painted.blocks.iter().map(|b| data.put(b.iter().copied())).collect(),
            words: self
                .words
                .as_ref()
                .map(|w| (data.numbers(w.map.iter().copied()), data.put(w.tiles.iter().copied()))),
            figure: self.figure.as_ref().map(|f| {
                let mut own = [[0u8; 3]; 16];
                own.iter_mut().zip(&f.colours).for_each(|(place, c)| *place = *c);
                (data.numbers(own.map(colour)), data.put(f.tiles()))
            }),
        };
        (data.0, places)
    }

    pub(super) fn data(&self) -> Vec<u8> {
        self.packed().0
    }
}

fn crossing(how: Crossing) -> &'static str {
    match how {
        Crossing::Cut => "CORTE",
        Crossing::Black => "NEGRO",
        Crossing::White => "BLANCO",
        Crossing::Slide => "DESLIZA",
        Crossing::Blinds => "PERSIANA",
    }
}

fn yes(is: bool) -> u8 {
    u8::from(is)
}

/// A scene in the code, and what comes before it.
fn scene(id: &str, n: usize, shot: &Shot, scene: &Scene) -> (String, String) {
    let (_, places) = shot.packed();
    let data = format!("sForgeCine_{id}_{n}");
    let at = |word: usize| if word == 0 { data.clone() } else { format!("{data} + {word}") };
    let mut before = format!("static const u32 {data}[] = INCBIN_U32(\"{}\");\n", data_file(id, n));
    let figure = shot.figure.as_ref().zip(places.figure).map(|(f, (colours, tiles))| {
        let beats = |name: &str, list: &[super::Beat]| {
            let each: Vec<String> =
                list.iter().map(|b| format!("{{{}, {}, {}}}", b.pose, yes(b.flip), b.frames)).collect();
            format!("static const struct ForgePaso {name}_{id}_{n}[] = {{{}}};\n", each.join(", "))
        };
        before += &beats("sForgeQuieta", &f.still);
        if !f.walk.is_empty() {
            before += &beats("sForgeAnda", &f.walk);
        }
        let walk = if f.walk.is_empty() { "NULL".to_string() } else { format!("sForgeAnda_{id}_{n}") };
        before += &format!(
            "static const struct ForgeFigura sForgeFigura_{id}_{n} = {{\n    .cuadros = {},\n    .colores = {},\n    .quieta = sForgeQuieta_{id}_{n},\n    .anda = {walk},\n    .bytes = {},\n    .cuadrosPorPostura = {},\n    .forma = {},\n    .tamano = {},\n    .ancho = {},\n    .pasosQuieta = {},\n    .pasosAnda = {},\n    .x = {{{}, {}}},\n    .y = {},\n    .cuando = {{{}, {}}},\n    .aparece = {},\n}};\n",
            at(tiles), at(colours), f.tiles().len(), f.width * f.height / 64, f.shape, f.size, f.width, f.still.len(),
            f.walk.len(), f.x[0], f.x[1], f.top, f.when[0], f.when[1], yes(f.appears),
        );
        format!("&sForgeFigura_{id}_{n}")
    });
    let null = || "NULL".to_string();
    let pictures: Vec<String> = shot
        .painted
        .views
        .iter()
        .zip(&places.maps)
        .map(|((block, _), map)| {
            let bytes = shot.painted.blocks[*block].len();
            format!("{{{}, {}, {bytes}}}", at(places.blocks[*block]), at(*map))
        })
        .collect();
    let arrow = shot.words.as_ref().map_or(NO_WORDS_ARROW, |w| w.arrow);
    let times = shot.times;
    let shake = if scene.motion == Motion::Shake { scene.moved() } else { 0 };
    let [from, to] = shot.way;
    let code = format!(
        "    {{\n        .imagenes = {{{}}},\n        .colores = {},\n        .letras = {},\n        .texto = {},\n        .figura = {},\n        .bytesLetras = {},\n        .cada = {},\n        .entra = {},\n        .esta = {},\n        .sale = {},\n        .cuantas = {},\n        .comoEntra = {},\n        .comoSale = {},\n        .espera = {},\n        .ancha = {},\n        .tiembla = {shake},\n        .de = {{{}, {}}},\n        .hasta = {{{}, {}}},\n        .flecha = {{{}, {}}},\n    }},\n",
        pictures.join(", "),
        at(places.colours),
        places.words.map_or_else(null, |(_, tiles)| at(tiles)),
        places.words.map_or_else(null, |(map, _)| at(map)),
        figure.unwrap_or_else(null),
        shot.words.as_ref().map_or(0, |w| w.tiles.len()),
        shot.every,
        times.enter,
        times.stay,
        times.leave,
        pictures.len(),
        crossing(scene.enter),
        crossing(scene.leave),
        yes(scene.wait),
        yes(shot.painted.margins.wide()),
        from.0,
        from.1,
        to.0,
        to.1,
        arrow.0,
        arrow.1,
    );
    (before, code)
}

pub(super) fn data_file(id: &str, n: usize) -> String {
    format!("{DATA}/{id}_{n}.bin")
}

/// What a scene of the game calls to play a movie.
pub(crate) fn native(id: &str) -> String {
    format!("ForgePelicula_{id}")
}

/// What comes after the movies that are not the opening. Only the ones that are used: the engine does not let there be
/// code nobody calls.
fn endings(movies: &[&Movie]) -> String {
    let some = |after| movies.iter().any(|m| m.id != INTRO && m.after == after);
    let mut out = String::new();
    if some(After::Title) {
        out += "\n// El juego vuelve a su principio, como al encenderlo.\nstatic void CB2_ForgeAlPrincipio(void)\n{\n    DoSoftReset();\n}\n";
    }
    if some(After::Credits) {
        out += "\n// Los créditos del juego, que al acabar vuelven al principio.\nstatic void CB2_ForgeCreditos(void)\n{\n    InitHeap(gHeap, HEAP_SIZE);\n    SetMainCallback2(CB2_StartCreditsSequence);\n}\n";
    }
    out
}

/// The whole file with the movies of the project.
pub(super) fn file(game: Game, movies: &[(&Movie, Vec<Shot>)]) -> String {
    let list: Vec<&Movie> = movies.iter().map(|(m, _)| *m).collect();
    let mut out = CODE.to_string() + &endings(&list);
    for (movie, shots) in movies {
        let id = &movie.id;
        let intro = *id == INTRO;
        let scenes: Vec<(String, String)> =
            shots.iter().zip(&movie.scenes).enumerate().map(|(n, (shot, s))| scene(id, n, shot, s)).collect();
        out += "\n";
        scenes.iter().for_each(|(before, _)| out += before);
        out += &format!("static const struct ForgeEscena sForgeEscenas_{id}[] = {{\n");
        scenes.iter().for_each(|(_, code)| out += code);
        let after = match (intro, movie.after, &movie.music) {
            (true, ..) => "CB2_InitTitleScreen",
            (_, After::Title, _) => "CB2_ForgeAlPrincipio",
            (_, After::Credits, _) => "CB2_ForgeCreditos",
            // What was heard on the map goes on, or starts again if the movie had a song of its own.
            (_, After::Play, None) => "CB2_ReturnToFieldContinueScript",
            (_, After::Play, Some(_)) => "CB2_ReturnToFieldContinueScriptPlayMapMusic",
        };
        out += &format!(
            "}};\nstatic const struct ForgePelicula sForgePelicula_{id} = {{\n    .escenas = sForgeEscenas_{id},\n    .despues = {after},\n    .musica = {},\n    .cuantas = ARRAY_COUNT(sForgeEscenas_{id}),\n    .seSalta = {},\n    .saltaABlanco = {},\n    .enElJuego = {},\n    .calla = {},\n}};\n\n",
            movie.music.as_deref().map_or("MUS_NONE", crate::gamedata::played),
            yes(movie.skip),
            // The title screen of Emerald comes out of white, and the one of FireRed out of black.
            yes(intro && game == Game::Emerald),
            yes(!intro),
            yes(intro || movie.after != After::Play || movie.music.is_some()),
        );
        out += &if intro {
            format!("// La intro: después de los créditos legales y antes de la portada.\nvoid ForgeIntro(void)\n{{\n    sCine.pelicula = &sForgePelicula_{id};\n    CB2_ForgeEmpieza();\n}}\n")
        } else {
            // The scene goes on when the game comes back from it, if it does.
            format!("// Orden de una escena.\nvoid {}(struct ScriptContext *ctx)\n{{\n    sCine.pelicula = &sForgePelicula_{id};\n    SetMainCallback2(CB2_ForgeEmpieza);\n}}\n", native(id))
        };
    }
    out
}
