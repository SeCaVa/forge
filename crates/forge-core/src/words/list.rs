//! From what the person calls the things of their world to every way the texts of the engine say them: in one or in
//! several, in capital letters, with an article that changes with it.

use super::text::{Entry, With};
use super::{Kind, Swap, Word, Words, KINDS};
use crate::project::{Base, Game};
use std::collections::{BTreeSet, HashSet};

/// How the engine says a thing.
#[derive(Default)]
struct Said {
    one: &'static [&'static str],
    many: &'static [&'static str],
    /// Of a woman.
    her: &'static [&'static str],
    hers: &'static [&'static str],
    feminine: bool,
    /// It is always in capital letters, whatever the rest of the text is like.
    letters: bool,
    /// The same word is said of one and of several.
    both: bool,
}

/// What says that there is one of something, of «él» and of «ella», and where it goes in front of it: next to it or to
/// another like it (1: «otro», «nuevo»), before those (2: «el», «este»), or before all of them (3: «todo»). So in «me
/// gusta mucho el Gimnasio» or in «igual que el del Pokémon», only what is of the word changes. Two of them that say
/// something else together are here as they are: «sobre todo», «de nuevo».
const ONE: [(&str, &str, u8); 77] = [
    ("sobre todo", "sobre todo", 3),
    ("de nuevo", "de nuevo", 3),
    ("por cierto", "por cierto", 3),
    ("éste es", "ésta es", 3),
    ("este es", "esta es", 3),
    ("ése es", "ésa es", 3),
    ("ese es", "esa es", 3),
    ("todo", "toda", 3),
    ("del", "de la", 3),
    ("al", "a la", 3),
    // «Más de un Pokémon está debilitado»: it is said of them.
    ("más de un", "más de una", 2),
    ("un solo", "una sola", 2),
    ("un sólo", "una sola", 2),
    ("el solo", "la sola", 2),
    ("el", "la", 2),
    ("un", "una", 2),
    ("este", "esta", 2),
    ("ese", "esa", 2),
    ("aquel", "aquella", 2),
    ("nuestro", "nuestra", 2),
    ("vuestro", "vuestra", 2),
    ("algún", "alguna", 2),
    ("ningún", "ninguna", 2),
    ("tu", "tu", 2),
    ("su", "su", 2),
    ("mi", "mi", 2),
    ("otro", "otra", 1),
    ("nuevo", "nueva", 1),
    ("mismo", "misma", 1),
    ("primer", "primera", 1),
    ("segundo", "segunda", 1),
    ("tercer", "tercera", 1),
    ("último", "última", 1),
    ("próximo", "próxima", 1),
    ("único", "única", 1),
    ("propio", "propia", 1),
    ("antiguo", "antigua", 1),
    ("mucho", "mucha", 1),
    ("buen", "buena", 1),
    ("querido", "querida", 1),
    ("extraño", "extraña", 1),
    ("mítico", "mítica", 1),
    ("pequeño", "pequeña", 1),
    ("bonito", "bonita", 1),
    ("precioso", "preciosa", 1),
    ("preciosísimo", "preciosísima", 1),
    ("encantador", "encantadora", 1),
    ("gran", "gran", 1),
    ("mejor", "mejor", 1),
    ("siguiente", "siguiente", 1),
    ("pobre", "pobre", 1),
    ("triste", "triste", 1),
    ("feroz", "feroz", 1),
    ("cierto", "cierta", 1),
    ("un antiguo {STR_VAR_2}", "una antigua {STR_VAR_2}", 2),
    ("dicho", "dicha", 2),
    ("menudo", "menuda", 2),
    ("cada", "cada", 2),
    ("qué", "qué", 2),
    ("cualquier", "cualquier", 2),
    ("raro", "rara", 1),
    ("curioso", "curiosa", 1),
    ("misterioso", "misteriosa", 1),
    ("experto", "experta", 1),
    ("perfecto", "perfecta", 1),
    ("séptimo", "séptima", 1),
    ("1.º", "1.ª", 1),
    ("primitivo y raro", "primitiva y rara", 1),
    ("valioso y fuerte", "valiosa y fuerte", 1),
    ("enorme y feroz", "enorme y feroz", 1),
    ("enorme", "enorme", 1),
    ("brutal", "brutal", 1),
    ("veloz", "veloz", 1),
    ("joven", "joven", 1),
    ("imponente", "imponente", 1),
    ("afortunado", "afortunada", 1),
    ("hiperfamoso", "hiperfamosa", 1),
];
/// The same, of several.
const SEVERAL: [(&str, &str, u8); 58] = [
    ("uno de", "una de", 3),
    ("alguno de", "alguna de", 3),
    ("ninguno de", "ninguna de", 3),
    ("otro de", "otra de", 3),
    ("muchos de", "muchas de", 3),
    ("algunos de", "algunas de", 3),
    ("varios de", "varias de", 3),
    ("pocos de", "pocas de", 3),
    ("todos", "todas", 3),
    ("los", "las", 2),
    ("unos", "unas", 2),
    ("estos", "estas", 2),
    ("esos", "esas", 2),
    ("aquellos", "aquellas", 2),
    ("nuestros", "nuestras", 2),
    ("vuestros", "vuestras", 2),
    ("algunos", "algunas", 2),
    ("ambos", "ambas", 2),
    ("otros", "otras", 1),
    ("muchos", "muchas", 1),
    ("muchísimos", "muchísimas", 1),
    ("demasiados", "demasiadas", 1),
    ("pocos", "pocas", 1),
    ("varios", "varias", 1),
    ("cuántos", "cuántas", 1),
    ("tantos", "tantas", 1),
    ("ciertos", "ciertas", 1),
    ("nuevos", "nuevas", 1),
    ("primeros", "primeras", 1),
    ("últimos", "últimas", 1),
    ("únicos", "únicas", 1),
    ("propios", "propias", 1),
    ("antiguos", "antiguas", 1),
    ("queridos", "queridas", 1),
    ("extraños", "extrañas", 1),
    ("raros", "raras", 1),
    ("míticos", "míticas", 1),
    ("exóticos", "exóticas", 1),
    ("simpáticos", "simpáticas", 1),
    ("magníficos", "magníficas", 1),
    ("preciosos", "preciosas", 1),
    ("preciosísimos", "preciosísimas", 1),
    ("cansados", "cansadas", 1),
    ("buenos", "buenas", 1),
    ("menudos", "menudas", 2),
    ("mismos", "mismas", 1),
    ("tantísimos", "tantísimas", 1),
    ("distintos", "distintas", 1),
    ("viejos", "viejas", 1),
    ("temidos", "temidas", 1),
    ("toscos", "toscas", 1),
    ("agotados", "agotadas", 1),
    ("enfurecidos", "enfurecidas", 1),
    ("orgullosos", "orgullosas", 1),
    ("intrépidos", "intrépidas", 1),
    ("duros", "duras", 1),
    ("listos y fuertes", "listas y fuertes", 1),
    ("prestados", "prestadas", 1),
];
/// What goes before several and does not change.
const MANY: [(&str, u8); 57] = [
    ("número de", 3),
    ("cantidad de", 3),
    ("montón de", 3),
    ("docena de", 3),
    ("grupo de", 3),
    ("par de", 3),
    ("pareja de", 3),
    ("tus", 2),
    ("sus", 2),
    ("mis", 2),
    ("dos", 1),
    ("tres", 1),
    ("cuatro", 1),
    ("cinco", 1),
    ("seis", 1),
    ("siete", 1),
    ("ocho", 1),
    ("nueve", 1),
    ("diez", 1),
    ("2", 1),
    ("3", 1),
    ("4", 1),
    ("5", 1),
    ("6", 1),
    ("7", 1),
    ("8", 1),
    ("9", 1),
    ("más", 1),
    ("cien", 1),
    ("demás", 1),
    ("grandes", 1),
    ("mejores", 1),
    ("fuertes", 1),
    ("pobres", 1),
    ("geniales", 1),
    ("leales", 1),
    ("feroces", 1),
    ("dulces", 1),
    ("adorables", 1),
    ("salvajes", 1),
    ("bastantes", 1),
    ("0", 1),
    ("01", 1),
    ("11", 1),
    ("21", 1),
    ("31", 1),
    ("41", 1),
    ("51", 1),
    ("61", 1),
    ("71", 1),
    ("81", 1),
    ("91", 1),
    ("{STR_VAR_1}", 1),
    ("{STR_VAR_2}", 1),
    ("{STR_VAR_3}", 1),
    ("innumerables", 1),
    ("elegantes", 1),
];
const MANY_EN: [&str; 24] = [
    "these",
    "those",
    "many",
    "some",
    "all",
    "several",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "other",
    "more",
    "both",
    "few",
    "certain",
    "different",
    "eligible",
    "rental",
    "30",
    "{STR_VAR_1}",
    "{STR_VAR_2}",
    "{STR_VAR_3}",
];
/// What says that there are several after a word that is the same for one and for several. And when it is only one.
const VERBS_EN: [&str; 7] = ["are", "aren't", "were", "weren't", "have", "haven't", "don't"];
const ONE_EN: [&str; 5] = ["a certain", "a different", "one more", "this", "a muscular"];
/// Before one of them in a question: «Does your Pokémon have a name?».
const WHOSE_EN: [&str; 9] = ["your", "this", "that", "the", "my", "his", "her", "their", "any"];
/// What is said of one after it, of «él»: with its last «o» as an «a», or one more «a», of «ella». And of several.
const SAID: [&str; 217] = [
    "abandonado",
    "aburrido",
    "acogedor",
    "acribillado",
    "activo",
    "actualizado",
    "acuático",
    "adecuado",
    "adormilado",
    "aéreo",
    "afortunado",
    "agotado",
    "agresivo",
    "alcanzado",
    "amarillo",
    "antiguo",
    "antiquísimo",
    "apasionado",
    "apreciado",
    "apto",
    "armado",
    "arrastrado",
    "asustadizo",
    "atemorizado",
    "atormentado",
    "atrapado",
    "aventurero",
    "avistado",
    "belicoso",
    "bello",
    "blanco",
    "bonito",
    "cambiado",
    "canino",
    "cansado",
    "caprichoso",
    "capturado",
    "cargado",
    "cariñoso",
    "carismático",
    "carnívoro",
    "casero",
    "cauteloso",
    "cauto",
    "cazador",
    "cerrado",
    "certificado",
    "chulo",
    "complejo",
    "completo",
    "complicado",
    "concentrado",
    "confuso",
    "congelado",
    "conocido",
    "consecutivo",
    "contento",
    "creado",
    "cualificado",
    "curado",
    "curandero",
    "debilitado",
    "debilucho",
    "decidido",
    "definitivo",
    "delicioso",
    "derrotado",
    "desaparecido",
    "desconcertado",
    "desconocido",
    "despiadado",
    "devorador",
    "dirigido",
    "dispuesto",
    "distinguido",
    "distinto",
    "dorado",
    "dormido",
    "duro",
    "eléctrico",
    "elegido",
    "embelesado",
    "embobado",
    "emocionado",
    "empapado",
    "enamorado",
    "encantado",
    "encantador",
    "encerrado",
    "entero",
    "entrenado",
    "envenenado",
    "equipado",
    "equivocado",
    "escalador",
    "esculpido",
    "escurridizo",
    "estupendo",
    "evolutivo",
    "extinto",
    "extraordinario",
    "fabuloso",
    "fallido",
    "famoso",
    "fantástico",
    "favorito",
    "feo",
    "fiero",
    "forastero",
    "fornido",
    "fosilizado",
    "frustrado",
    "furioso",
    "fusionado",
    "ganador",
    "gigantesco",
    "gordo",
    "guapo",
    "guardado",
    "guardador",
    "herido",
    "hermoso",
    "huérfano",
    "incluido",
    "indefenso",
    "inexperto",
    "infectado",
    "ingenioso",
    "inquieto",
    "intercambiado",
    "intoxicado",
    "lanzado",
    "legendario",
    "lento",
    "leñador",
    "licuador",
    "listo",
    "llamado",
    "lleno",
    "longevo",
    "magnífico",
    "malo",
    "marino",
    "mejorado",
    "meticuloso",
    "mío",
    "misericordioso",
    "misterioso",
    "mítico",
    "molesto",
    "mono",
    "morado",
    "muerto",
    "musculoso",
    "necesario",
    "negro",
    "nocturno",
    "novato",
    "nuevo",
    "oculto",
    "ocupado",
    "ordenado",
    "oscuro",
    "paralizado",
    "pegajoso",
    "peligroso",
    "pequeño",
    "pesado",
    "pescado",
    "pescador",
    "picapedrero",
    "poderoso",
    "preferido",
    "prehistórico",
    "prendado",
    "preparado",
    "prestado",
    "prometido",
    "propio",
    "psíquico",
    "quemado",
    "querido",
    "rápido",
    "rarísimo",
    "raro",
    "receloso",
    "registrado",
    "relojero",
    "repleto",
    "respectivo",
    "respetado",
    "retirado",
    "robusto",
    "rocoso",
    "rodeado",
    "rojo",
    "sano",
    "seguido",
    "seleccionado",
    "siniestro",
    "sintético",
    "sorprendido",
    "sucio",
    "superraro",
    "suyo",
    "teleadicto",
    "terrorífico",
    "tosco",
    "tranquilo",
    "tremendo",
    "tumbado",
    "tuyo",
    "único",
    "vacío",
    "venenoso",
    "veterano",
    "violento",
];
/// What is said after it and changes in another way, or only when there is one.
const PHRASES: [(&str, &str); 17] = [
    ("bueno", "buena"),
    ("visto", "vista"),
    ("válido", "válida"),
    ("vencido", "vencida"),
    ("volador", "voladora"),
    ("seguro de sí", "segura de sí"),
    ("mono, redondo y blando", "mona, redonda y blanda"),
    // «Un Pokémon es algo único»: it is said of «algo».
    ("algo único", "algo único"),
    ("como el tuyo", "como la tuya"),
    ("mejor que el mío", "mejor que la mía"),
    ("al que", "a la que"),
    ("con el que", "con la que"),
    ("contra el que", "contra la que"),
    ("del que", "de la que"),
    ("mira a su alrededor inquieto", "mira a su alrededor inquieta"),
    ("mira las estanterías inquieto", "mira las estanterías inquieta"),
    ("mira tus huellas muy contento", "mira tus huellas muy contenta"),
];
/// The same, when there are several.
const PHRASES_MANY: [(&str, &str); 28] = [
    ("tan buenos", "tan buenas"),
    ("más buenos", "más buenas"),
    ("vistos", "vistas"),
    ("válidos", "válidas"),
    ("vencidos", "vencidas"),
    ("vivos", "vivas"),
    ("voladores", "voladoras"),
    ("Psíquicos", "Psíquicas"),
    ("seguros de sí", "seguras de sí"),
    ("duros como ellos solos", "duras como ellas solas"),
    ("como los tuyos", "como las tuyas"),
    ("capturados ordenados", "capturadas ordenadas"),
    ("avistados ordenados", "avistadas ordenadas"),
    ("muy buenos", "muy buenas"),
    ("muy buenos amigos", "muy buenas amigas"),
    ("solos", "solas"),
    ("hechos con", "hechas con"),
    ("hechos polvo", "hechas polvo"),
    ("hechos a medida", "hechas a medida"),
    ("los mejores", "las mejores"),
    ("los más fuertes", "las más fuertes"),
    ("a los que", "a las que"),
    ("con los que", "con las que"),
    ("contra los que", "contra las que"),
    ("de los que", "de las que"),
    ("Eléctricos", "Eléctricas"),
    ("muy distintos", "muy distintas"),
    ("muy pesados", "muy pesadas"),
];
/// What is said of several and does not change: after a word that is the same for one and for several, it tells them.
const ALIKE: [&str; 27] = [
    "adorables",
    "anteriores",
    "capaces",
    "coincidentes",
    "decentes",
    "débiles",
    "diferentes",
    "dulces",
    "elegantes",
    "feroces",
    "fuertes",
    "geniales",
    "grandes",
    "iguales",
    "incapaces",
    "increíbles",
    "inteligentes",
    "invencibles",
    "invisibles",
    "leales",
    "mejores",
    "participantes",
    "salvajes",
    "siguientes",
    "terrestres",
    "veloces",
    "verdes",
];
/// What there may be between it and what is said of it: of one, of several, and of either.
const IS: [&str; 33] = [
    "está",
    "estaba",
    "es",
    "parece",
    "será",
    "sería",
    "sea",
    "fue",
    "fuera",
    "era",
    "esté",
    "estará",
    "estuvo",
    "queda",
    "quedó",
    "quedará",
    "sigue",
    "caerá",
    "parece ser",
    "parece estar",
    "puede ser",
    "puede estar",
    "debe ser",
    "debe de ser",
    "debe estar",
    "debe de estar",
    "ha sido",
    "ha estado",
    "se siente",
    "se ha quedado",
    "se quedó",
    "se vuelve",
    "se queda",
];
const ARE: [&str; 36] = [
    "están",
    "estaban",
    "son",
    "parecen",
    "serán",
    "serían",
    "sean",
    "fueron",
    "fueran",
    "eran",
    "estén",
    "estarán",
    "estuvieron",
    "quedan",
    "quedaron",
    "quedarán",
    "siguen",
    "caerán",
    "caigan",
    "vivan",
    "parecen ser",
    "parecen estar",
    "pueden ser",
    "pueden estar",
    "deben ser",
    "deben de ser",
    "deben estar",
    "deben de estar",
    "deberían estar",
    "han sido",
    "han estado",
    "se sienten",
    "se han quedado",
    "se quedaron",
    "se vuelven",
    "se quedan",
];
const BETWEEN: [&str; 23] = [
    "tan",
    "muy",
    "más",
    "bien",
    "poco",
    "algo",
    "aún",
    "ya",
    "no",
    "todavía",
    "también",
    "que",
    "realmente",
    "sumamente",
    "especialmente",
    "demasiado",
    "un poco",
    "de fuego",
    "de tipo Bicho",
    "muy, pero que muy",
    "del campo",
    "del equipo {B_EFF_TEAM1}",
    "de {PLAYER}",
];
/// After these it is never what is talked of: in «el dueño de un Pokémon está contento» it is the owner. With what goes
/// between, and as it is for «ella».
const AFTER: [&str; 7] = ["de", "a", "con", "en", "sin", "por", "para"];
const WHICH: [(&str, &str); 7] =
    [("un ", "una "), ("este ", "esta "), ("ese ", "esa "), ("mi ", "mi "), ("tu ", "tu "), ("su ", "su "), ("", "")];
/// The ones of [`IS`] that are said the most.
const IS_MOSTLY: [&str; 12] =
    ["es", "está", "era", "estaba", "será", "sería", "fue", "parece", "sigue", "queda", "puede ser", "debe ser"];
/// Neither is it after these: «capturar un Pokémon es complicado».
const TO_DO: [&str; 14] = [
    "capturar",
    "atrapar",
    "tener",
    "criar",
    "entrenar",
    "ver",
    "conseguir",
    "encontrar",
    "perder",
    "elegir",
    "llevar",
    "cambiar",
    "liberar",
    "cuidar",
];
/// What goes before one, with «el», and what goes before «ella».
const WITH_EL: [(&str, &str); 7] = [
    ("el", "la"),
    ("del", "de la"),
    ("al", "a la"),
    ("un", "una"),
    ("más de un", "más de una"),
    ("algún", "alguna"),
    ("ningún", "ninguna"),
];
/// What «Pokémon» goes after without being what is talked of: in «un combate Pokémon reñido», it is the battle.
const OF_POKEMON: [&str; 41] = [
    "caja",
    "cajas",
    "campeón",
    "casa",
    "centro",
    "centros",
    "club",
    "combate",
    "combates",
    "concurso",
    "concursos",
    "diario",
    "doctor",
    "entrenador",
    "entrenadora",
    "entrenadoras",
    "entrenadores",
    "equipo",
    "escuela",
    "gimnasio",
    "gimnasios",
    "guardería",
    "huevo",
    "huevos",
    "laboratorio",
    "laboratorios",
    "liga",
    "lotería",
    "mansión",
    "movimiento",
    "movimientos",
    "mundo",
    "noticias",
    "profesor",
    "profesora",
    "pájaro",
    "pájaros",
    "revista",
    "tienda",
    "tiendas",
    "torre",
];
/// After these, the name of the region takes its article.
const TO_REGION: [&str; 24] = [
    "de", "a", "en", "por", "todo", "hasta", "sobre", "que", "y", "con", "para", "desde", "hacia", "llenar",
    "recorrer", "visitar", "conocer", "explorar", "es", "entre", "como", "tras", "ni", "o",
];

const BALLS: [&str; 28] = [
    "Super", "Ultra", "Master", "Honor", "Sana", "Malla", "Nido", "Buceo", "Ocaso", "Turno", "Veloz", "Acopio", "Lujo",
    "Nivel", "Cebo", "Luna", "Amigo", "Amor", "Rapid", "Peso", "Ensueño", "Safari", "Competi", "Parque", "Ente",
    "Gloria", "Extraña", "Cojín",
];
const BALLS_EN: [&str; 27] = [
    "Great", "Ultra", "Master", "Premier", "Heal", "Net", "Nest", "Dive", "Dusk", "Timer", "Quick", "Repeat", "Luxury",
    "Level", "Lure", "Moon", "Friend", "Love", "Fast", "Heavy", "Dream", "Safari", "Sport", "Park", "Beast", "Cherish",
    "Strange",
];

/// The other words of the engine with «Poké» inside. They lose it when the Pokémon are called something else.
const OTHERS: [(&str, &str); 41] = [
    ("Criapokémon", "Criador"),
    ("Pokémaníacos", "Maníacos"),
    ("Pokémaníaco", "Maníaco"),
    ("PokéManíacos", "Maníacos"),
    ("PokéManíaco", "Maníaco"),
    ("PokéColector", "Colector"),
    ("Pokécolector", "Colector"),
    ("PokéAbu", "Abu"),
    ("Pokéabu", "Abu"),
    ("Pokéfan", "Fan"),
    ("PokéGuarda", "Guarda"),
    ("Pokéguardas", "Guardas"),
    ("Pokéguarda", "Guarda"),
    ("Pokérus", "Virus"),
    ("Poké Flauta", "Flauta"),
    ("Pokéflauta", "Flauta"),
    ("Poké Tele", "Tele"),
    ("Poké tele", "tele"),
    ("Poké Muñecos", "Muñecos"),
    ("Poké Muñeco", "Muñeco"),
    ("Pokémuñecos", "Muñecos"),
    ("Pokémuñeco", "Muñeco"),
    ("Pokémuñeca", "Muñeca"),
    ("Pokéseñuelo", "Señuelo"),
    ("Pokéradar", "Radar"),
    ("Pokécartas", "Cartas"),
    ("Pokécomprador", "Comprador"),
    ("Pokémaestros", "Maestros"),
    ("Pokémontañeros", "Montañeros"),
    ("PokéAcertijo", "Acertijo"),
    ("Pokémaniacs", "Maniacs"),
    ("Pokémaniac", "Maniac"),
    ("Pokéshi Doll", "Kokeshi Doll"),
    ("Poké Flute", "Flute"),
    ("Poké Radar", "Radar"),
    ("Poké Doll", "Doll"),
    ("Poké Toy", "Toy"),
    ("Pokérus", "Virus"),
    ("Pokéfans", "Fans"),
    ("Pokéathlon", "Athlon"),
    ("Pokéathlete", "Athlete"),
];

/// What has the word for the bag inside and is something else: an item, and what the Pokédex says of two Pokémon.
const NOT_THE_BAG: [&str; 3] = ["Mochila Escape", "Trash Bag", "Poison Bag"];

const POKEMON: &[&str] = &["Pokémon", "POKéMON", "POKÉMON", "pokémon", "Pokemon", "{PKMN}", "PKMN", "Pkmn", "PkMn"];

fn said(kind: Kind, base: Base, game: Game) -> Said {
    let of = |one, many, feminine| Said { one, many, feminine, ..Said::default() };
    let es = base == Base::Castellano;
    match kind {
        Kind::Pokemon => Said { both: true, ..of(POKEMON, &[], false) },
        Kind::Ball => of(&["Poké Ball", "POKé BALL", "poké ball"], &["Poké Balls", "POKé BALLS", "poké balls"], true),
        Kind::Pokedex if es => Said { both: true, ..of(&["Pokédex", "PokéDex", "POKéDEX", "pokédex"], &[], true) },
        Kind::Pokedex => of(&["Pokédex", "PokéDex", "POKéDEX"], &["Pokédexes", "POKéDEXES"], false),
        Kind::Trainer if es => Said {
            her: &["Entrenadora", "entrenadora", "ENTRENADORA"],
            hers: &["Entrenadoras", "entrenadoras", "ENTRENADORAS"],
            ..of(&["Entrenador", "entrenador", "ENTRENADOR"], &["Entrenadores", "entrenadores", "ENTRENADORES"], false)
        },
        Kind::Trainer => of(&["Trainer", "trainer", "TRAINER"], &["Trainers", "trainers", "TRAINERS"], false),
        Kind::Center if es => of(&["Centro Pokémon", "Centro Pkmn"], &["Centros Pokémon"], false),
        Kind::Center => of(
            &["POKéMON CENTER", "Pokémon Center", "POKéCENTER"],
            &["POKéMON CENTERS", "Pokémon Centers", "POKéCENTERS"],
            false,
        ),
        Kind::Mart if es => of(&["Tienda Pokémon", "Tienda Pkmn"], &["Tiendas Pokémon"], true),
        Kind::Mart => of(
            &["POKéMON MART", "Pokémon Mart", "POKé MART", "Poké Mart", "MART"],
            &["POKéMON MARTS", "Pokémon Marts", "POKé MARTS", "MARTS"],
            false,
        ),
        Kind::League if es => of(&["Liga Pokémon"], &["Ligas Pokémon"], true),
        Kind::League => of(&["POKéMON LEAGUE", "Pokémon League"], &["POKéMON LEAGUES"], false),
        Kind::Gym if es => of(&["Gimnasio", "gimnasio", "GIMNASIO"], &["Gimnasios", "gimnasios", "GIMNASIOS"], false),
        Kind::Gym => of(&["POKéMON GYM", "GYM", "Gym"], &["POKéMON GYMS", "GYMS", "Gyms"], false),
        // «Los PC», «los Pokénav», «los Pokécubo».
        Kind::Pc => Said { letters: true, both: es, ..of(&["PC"], &["PCs"], false) },
        Kind::Pokenav if es => Said {
            both: true,
            ..of(&["Pokénav", "PokéNav", "POKéNAV", "Pokénavegador"], &["Pokénavegadores", "Pokénavs"], false)
        },
        Kind::Pokenav => of(&["POKéNAV", "PokéNav", "Pokénav"], &["POKéNAVS", "PokéNavs"], false),
        Kind::Pokeblock => {
            Said { letters: !es, both: es, ..of(&["{POKEBLOCK}"], &["{POKEBLOCK}s", "{POKEBLOCK}S"], false) }
        }
        Kind::Bag if es => of(&["Mochila", "mochila", "MOCHILA"], &["Mochilas", "mochilas", "MOCHILAS"], true),
        // With a small letter it is any other bag: «I need a punching bag!».
        Kind::Bag => of(&["Bag", "BAG"], &["Bags", "BAGS"], false),
        Kind::Region if game == Game::Firered => of(&["Kanto", "KANTO"], &[], false),
        Kind::Region => of(&["Hoenn", "HOENN"], &[], false),
    }
}

/// The word a kind is known by, to show it.
pub(super) fn name(kind: Kind, base: Base, game: Game) -> &'static str {
    match kind {
        Kind::Pokeblock if base == Base::Castellano => "Pokécubo",
        Kind::Pokeblock => "Pokéblock",
        _ => said(kind, base, game).one[0],
    }
}

/// Whether the engine says it of «ella».
pub(super) fn feminine(kind: Kind, base: Base, game: Game) -> bool {
    base == Base::Castellano && said(kind, base, game).feminine
}

/// The first letters of the words of the engine that mean something of this kind, to look for the files they are in.
pub(super) fn roots(kind: Kind, base: Base, game: Game) -> Vec<&'static str> {
    let all = said(kind, base, game);
    let mut out: Vec<&str> = [all.one, all.many, all.her, all.hers].concat();
    // Two words can be in two lines: the first one is enough to find them.
    out.iter_mut().for_each(|w| *w = w.split(' ').next().unwrap_or(w));
    if kind == Kind::Ball {
        out.extend(["Ball", "ball", "BALL"]);
    }
    if kind == Kind::Pokemon {
        out.extend(["Pok", "POK", "pokémon"]);
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The words of the engine for the things of the world, in the two languages, with the Pokémon after the rest: «Centro
/// Pokémon» is told by «Centro», that is in fewer places.
pub(super) fn nouns() -> [Vec<&'static str>; 2] {
    let of = |(base, game)| KINDS.map(|kind| (kind, said(kind, base, game)));
    let every = [(Base::Castellano, Game::Emerald), (Base::Ingles, Game::Firered)].into_iter().flat_map(of);
    let every = every.filter(|(kind, _)| *kind != Kind::Pokemon).flat_map(|(_, s)| [s.one, s.many, s.her, s.hers]);
    let words = every.flatten().flat_map(|s| s.split(' ')).chain(["Ball", "ball", "BALL"]);
    let no = |w: &&str| POKEMON.contains(w) || ["Poké", "POKé", "poké"].contains(w);
    let others: BTreeSet<&str> = words.filter(|w| !no(w)).collect();
    [others.into_iter().collect(), POKEMON.to_vec()]
}

/// The word that finds the files where something of the list is said: the one of the thing it is about (see [`nouns`]),
/// or else the longest one.
pub(super) fn telling<'a>(from: &'a str, nouns: &[Vec<&str>; 2]) -> &'a str {
    let size = |w: &&str| w.chars().count();
    let inside = |w: &&str| from.find(*w).map(|at| &from[at..at + w.len()]);
    let of = |nouns: &[&str]| nouns.iter().filter_map(inside).max_by_key(size);
    nouns.iter().find_map(|n| of(n)).or_else(|| from.split(' ').max_by_key(size)).unwrap_or(from)
}

// ---------------------------------------------------------------- letters

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

fn small(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or(String::new(), |c| c.to_lowercase().chain(chars).collect())
}

/// Written all in capital letters. The engine writes «POKéMON», with a small «é».
fn shouted(s: &str) -> bool {
    s.chars().filter(|c| c.is_uppercase()).count() > 1 && !s.chars().any(|c| c.is_lowercase() && c != 'é')
}

/// A word of the person's, written as the engine writes its own.
fn like(from: &str, to: &str) -> String {
    if from.starts_with('{') || matches!(from, "PKMN") {
        to.to_string()
    } else if shouted(from) {
        to.to_uppercase()
    } else if from.starts_with(char::is_lowercase) {
        small(to)
    } else {
        capital(to)
    }
}

/// The parts of a name that say how many: in «casa de luz», the first one.
fn each(name: &str, how: impl Fn(&str) -> String) -> String {
    let words: Vec<&str> = name.split(' ').collect();
    let end = words.iter().position(|w| ["de", "del", "of"].contains(w)).unwrap_or(words.len());
    let parts = words.iter().enumerate().map(|(n, w)| if n < end { how(w) } else { w.to_string() });
    parts.collect::<Vec<_>>().join(" ")
}

/// How several of them are called, unless the person says so.
pub(crate) fn plural(name: &str, base: Base) -> String {
    if base == Base::Ingles {
        return crate::names::several_in_english(name);
    }
    each(name, |w| {
        let Some(last) = w.chars().last().map(|c| c.to_ascii_lowercase()) else { return String::new() };
        match last {
            'a' | 'e' | 'i' | 'o' | 'u' | 'á' | 'é' | 'ó' => format!("{w}s"),
            's' | 'x' => w.to_string(),
            'z' => format!("{}ces", &w[..w.len() - 1]),
            // «ción» → «ciones»
            _ => {
                let plain = w.chars().rev().nth(1).and_then(|c| "áéíóú".find(c).map(|at| ("aeiou", at / 2, c)));
                match plain {
                    Some((vowels, at, c)) if w.is_char_boundary(w.len() - last.len_utf8()) => {
                        let stem = &w[..w.len() - last.len_utf8() - c.len_utf8()];
                        format!("{stem}{}{last}es", &vowels[at..=at])
                    }
                    _ => format!("{w}es"),
                }
            }
        }
    })
}

/// Whether it is one of those that are said of «ella» and go with «el»: the ones that begin with the loudest of their
/// letters, an «a»: «el alma», but «la arena».
fn loud(name: &str) -> bool {
    let first = name.split(' ').next().unwrap_or_default().to_lowercase();
    let first = first.strip_prefix('h').unwrap_or(&first);
    if !first.starts_with('a') || first.contains(['á', 'é', 'í', 'ó', 'ú']) {
        return first.starts_with('á');
    }
    // How many times the voice goes up and down: two vowels together are one, unless both of them are loud.
    let (mut beats, mut before) = (0, ' ');
    for c in first.chars() {
        let strong = |c: char| "aeo".contains(c);
        beats += ("aeiou".contains(c) && (!"aeiou".contains(before) || (strong(c) && strong(before)))) as usize;
        before = c;
    }
    beats == if first.ends_with(['a', 'e', 'i', 'o', 'u', 'n', 's']) { 2 } else { 1 }
}

/// How a woman is called, unless the person says so.
pub(crate) fn hers(name: &str) -> String {
    each(name, |w| match w.chars().last() {
        Some('o') => format!("{}a", &w[..w.len() - 1]),
        Some('r' | 'n' | 'z' | 'l') => format!("{w}a"),
        _ => w.to_string(),
    })
}

/// Whether a word is said of «ella», going by how it ends.
pub(crate) fn sounds_feminine(name: &str) -> bool {
    let first = name.split(' ').next().unwrap_or_default().to_lowercase();
    ["a", "as", "dad", "tad", "ción", "sión", "ez", "triz", "tud"].iter().any(|end| first.ends_with(end))
}

// ---------------------------------------------------------------- the list

struct List {
    out: Vec<Entry>,
    known: HashSet<(String, u8, bool)>,
}

impl List {
    /// The first one that is said of something stays.
    fn put(&mut self, from: impl Into<String>, to: impl Into<String>) {
        let (from, to) = (from.into(), to.into());
        if from != to {
            self.tie(from, to, With::default());
        }
    }

    /// The same, with what it goes with. One that says the same has a place in the sentence too.
    fn tie(&mut self, from: impl Into<String>, to: impl Into<String>, with: With) {
        let (from, to) = (from.into(), to.into());
        // Of what goes before a word, there is one for each word it can go before.
        if self.known.insert((from.clone(), if with.tied > 0 { with.sets } else { with.needs }, with.tied > 0)) {
            self.out.push(Entry { with, ..Entry::new(from, to) });
        }
    }

    /// Something that goes before a word, and the word: as inside a sentence, as at the start of one, and shouted.
    fn before(&mut self, (from, to): (&str, &str), (word, new): (&str, &str)) {
        self.put(format!("{from} {word}"), format!("{to} {new}"));
        self.put(format!("{} {word}", capital(from)), format!("{} {new}", capital(to)));
        if shouted(word) {
            self.put(format!("{} {word}", from.to_uppercase()), format!("{} {new}", to.to_uppercase()));
        }
    }
}

/// The places of a sentence next to a word (see [`With`]). After a word that is the same for one and for several, with
/// nothing before it that tells, anything may be said of it.
struct Places {
    one: u8,
    many: u8,
    after: u8,
    said: u8,
    after_many: u8,
    said_many: u8,
}

impl Places {
    fn of(kind: Kind) -> Places {
        let first = kind as u8 * With::PLACES;
        let [one, many, after, said, after_many, said_many] = [1, 2, 3, 4, 5, 6].map(|n| first + n);
        Places { one, many, after, said, after_many, said_many }
    }
}

/// What is said around a word of the engine in Spanish: what goes before it says how many there are, and it changes with
/// what goes after it when the word is no longer said of «él» but of «ella», or the other way.
fn around(list: &mut List, at: &Places, was: bool, now: bool) {
    let mut say = |him: &str, her: &str, with: With| {
        let [from, to] = [was, now].map(|she| shouts(if she { her } else { him }));
        from.into_iter().zip(to).for_each(|(from, to)| list.tie(from, to, with));
    };
    let before = |sets, tied| With { sets, tied, ..With::default() };
    ONE.iter().for_each(|(him, her, far)| say(him, her, before(at.one, *far)));
    SEVERAL.iter().for_each(|(him, her, far)| say(him, her, before(at.many, *far)));
    MANY.iter().for_each(|(same, far)| say(same, same, before(at.many, *far)));
    if was == now {
        return;
    }
    for (after, said, one) in [(at.after, at.said, true), (at.after_many, at.said_many, false)] {
        let with = |needs, sets| With { needs, sets, tied: 0 };
        for him in SAID {
            let her = of_her(him);
            if one {
                say(him, &her, with(after, said));
            }
            say(&plural(him, Base::Castellano), &format!("{her}s"), with(after, said));
        }
        PHRASES.iter().filter(|_| one).for_each(|(him, her)| say(him, her, with(after, said)));
        PHRASES_MANY.iter().for_each(|(him, her)| say(him, her, with(after, said)));
        IS.iter().filter(|_| one).for_each(|same| say(same, same, with(after, after)));
        ARE.iter().chain(&BETWEEN).for_each(|same| say(same, same, with(after, after)));
        // «Salvajes devoradores de bayas».
        ALIKE.iter().filter(|_| !one).for_each(|same| say(same, same, with(after, after)));
        // «Heridos o debilitados».
        ["y", "o"].iter().for_each(|same| say(same, same, with(said, after)));
    }
}

/// As it is, at the start of a sentence, and shouted.
fn shouts(s: &str) -> [String; 3] {
    [s.to_string(), capital(s), s.to_uppercase()]
}

/// Everything that is said of several of them, of «él» and of «ella».
fn of_several() -> Vec<(String, String)> {
    let said = SAID.iter().map(|him| (plural(him, Base::Castellano), of_her(him) + "s"));
    let phrases = PHRASES_MANY.iter().map(|(him, her)| (him.to_string(), her.to_string()));
    said.chain(phrases).chain(ALIKE.iter().map(|s| (s.to_string(), s.to_string()))).collect()
}

/// What is said of «ella» when that is said of «él».
fn of_her(him: &str) -> String {
    him.strip_suffix('o').map_or_else(|| format!("{him}a"), |stem| format!("{stem}a"))
}

fn word(list: &mut List, kind: Kind, said: &Said, w: &Word, base: Base) {
    let es = base == Base::Castellano;
    let one = w.one.trim();
    let many = w.many.clone().unwrap_or_else(|| plural(one, base));
    let now = es && w.feminine.unwrap_or_else(|| sounds_feminine(one));
    let write = |from: &str, to: &str| if said.letters { to.to_string() } else { like(from, to) };
    let differs = many != one;
    let turns = es && now != said.feminine && kind != Kind::Region;
    let at = Places::of(kind);
    // The balls are told from any other by what goes before them.
    let tied = turns || (es && ((said.both && differs) || kind == Kind::Ball));
    if tied {
        around(list, &at, said.feminine, now);
    }
    let with = |needs, sets| With { needs, sets: if es { sets } else { 0 }, tied: 0 };
    for from in said.one {
        let new = write(from, one);
        if tied {
            list.tie(*from, &new, with(at.one, at.after));
        }
        if said.both && tied {
            let several = write(from, &many);
            list.tie(*from, &several, with(at.many, at.after_many));
            // With nothing before it, what is said of them tells that there are several: «de Pokémon raros». After what
            // says that there is one, it is said of something else, and so is what comes next: «las cenizas de mi
            // Pokémon están guardadas».
            for (him, her) in of_several() {
                let [was, now] = [said.feminine, now].map(|she| if she { &her } else { &him });
                let sets = if him == her { at.after_many } else { at.said_many };
                list.tie(format!("{from} {was}"), format!("{several} {now}"), with(0, sets));
                list.tie(format!("{from} {was}"), format!("{new} {was}"), with(at.one, at.one));
            }
            for are in ARE {
                list.tie(format!("{from} {are}"), format!("{several} {are}"), with(0, at.after_many));
                list.tie(format!("{from} {are}"), format!("{new} {are}"), with(at.one, at.one));
            }
        } else if said.both && differs {
            let several = like(from, &many);
            MANY_EN.iter().for_each(|b| list.before((b, b), (from, &several)));
            for are in VERBS_EN {
                list.put(format!("{from} {are}"), format!("{several} {are}"));
                ONE_EN.iter().for_each(|b| list.before((b, b), (&format!("{from} {are}"), &format!("{new} {are}"))));
            }
            // As it is written in a dialogue.
            if said.one[..2].contains(from) {
                let (was, now) = (format!("{from} have"), format!("{new} have"));
                for does in ["does", "doesn't"] {
                    for whose in WHOSE_EN.map(|whose| format!("{does} {whose}")) {
                        list.before((&whose, &whose), (&was, &now));
                    }
                }
                let a = if one.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
                list.before(("a", a), (&was, &now));
            }
            // «Twenty-one more» are several.
            list.before(("-one more", "-one more"), (from, &several));
            // «This POKéMON GYM» is not one of them.
            ONE_EN.iter().filter(|b| **b != "this").for_each(|b| list.before((b, b), (from, &new)));
            list.put(format!("different {from} types"), format!("different {new} types"));
        }
        if now && loud(one) && kind != Kind::Region {
            with_el(list, &at, said.feminine, from, &new);
        }
        if turns || (now && loud(one)) {
            let [was, now] = [said.feminine, now && !loud(one)].map(|she| if she { "una" } else { "un" });
            list.put(format!("{was} “{from}"), format!("{now} “{new}"));
        }
        if !es && one.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']) {
            list.before(("a", "an"), (from, &new));
        }
        if kind == Kind::Region && es && w.article {
            let the = if now && !loud(one) { "la" } else { "el" };
            for before in TO_REGION {
                let joined = match (before, the) {
                    ("de", "el") => "del".into(),
                    ("a", "el") => "al".into(),
                    ("todo", _) if now => format!("toda {the}"),
                    _ => format!("{before} {the}"),
                };
                list.before((before, &joined), (from, &new));
            }
        }
        if *from != new {
            list.tie(*from, new, with(0, at.after));
        }
    }
    if turns {
        of_others(list, kind, said, one, now);
    }
    for from in said.many {
        let new = write(from, &many);
        if tied {
            list.tie(*from, &new, with(at.many, at.after_many));
        }
        if *from != new {
            list.tie(*from, new, with(0, at.after_many));
        }
    }
    let her = w.her.clone().unwrap_or_else(|| hers(one));
    let hers = w.hers.clone().unwrap_or_else(|| plural(&her, base));
    for from in said.her {
        let new = like(from, &her);
        if loud(&her) {
            WITH_EL.iter().for_each(|(him, her)| list.before((her, him), (from, &new)));
        }
        list.put(*from, new);
    }
    said.hers.iter().for_each(|from| list.put(*from, like(from, &hers)));
}

/// What goes right before a word that is said of «ella» and begins with a loud «a»: «el alma», «del alma», «un alma».
fn with_el(list: &mut List, at: &Places, was: bool, from: &str, new: &str) {
    // «Una de la Ball»: that «de» goes with what is next to it before it goes with what is before.
    let of = SEVERAL.iter().map(|(_, her, _)| *her).chain(MANY.map(|(same, _)| same));
    for what in of.filter_map(|s| s.strip_suffix(" de")).filter(|_| was) {
        for (la, del) in shouts(&format!("{what} de la")).iter().zip(shouts(&format!("{what} del"))) {
            list.tie(format!("{la} {from}"), format!("{del} {new}"), With { sets: at.after, ..With::default() });
        }
    }
    for (him, her) in WITH_EL {
        for (was, him) in shouts(if was { her } else { him }).iter().zip(shouts(him)) {
            let mut put = |needs, sets| {
                list.tie(format!("{was} {from}"), format!("{him} {new}"), With { needs, sets, tied: 0 });
            };
            put(0, at.after);
            // «El del Pokémon», «mis Pokémon raros del PC»: what goes before is said of something else.
            if him.eq_ignore_ascii_case("del") || him.eq_ignore_ascii_case("al") {
                put(at.one, 0);
                put(at.many, 0);
            }
        }
    }
}

/// Where what comes next is not said of it but of what goes before: «el dueño de un Pokémon está contento».
fn of_others(list: &mut List, kind: Kind, said: &Said, one: &str, now: bool) {
    let main = kind == Kind::Pokemon;
    if !main && ![Kind::Trainer, Kind::Gym, Kind::Pc, Kind::Bag].contains(&kind) {
        return;
    }
    let she = |her: bool, (him, hers): (&'static str, &'static str), is_new: bool| match him {
        // «Un alma», but «esta alma».
        "un " if is_new && her && loud(one) => him,
        _ if her => hers,
        _ => him,
    };
    let the = |her: bool, before: &str, is_new: bool| match before {
        "de" if her && !(is_new && loud(one)) => "de la",
        "de" => "del",
        _ if her && !(is_new && loud(one)) => "a la",
        _ => "al",
    };
    let verbs: &[&str] = if main { &IS } else { &IS_MOSTLY };
    // As it is written when nobody shouts.
    let written = |w: &&&str| said.letters || (!shouted(w) && !w.contains('{'));
    let forms = said.one.iter().filter(written).take(if main { 1 } else { 2 });
    for from in forms {
        let new = if said.letters { one.to_string() } else { like(from, one) };
        let mut put = |was: String, is: String| {
            // «El entrenador del Gimnasio está cansado»: who is tired may be another of them.
            let sets = if was.starts_with("de") { With::BACK } else { 0 };
            for verb in verbs {
                for (was, is) in [(was.clone(), is.clone()), (capital(&was), capital(&is))] {
                    let with = With { sets, ..With::default() };
                    list.tie(format!("{was}{from} {verb}"), format!("{is}{new} {verb}"), with);
                }
            }
        };
        for before in AFTER {
            for which in WHICH {
                let [was, is] = [she(said.feminine, which, false), she(now, which, true)];
                put(format!("{before} {was}"), format!("{before} {is}"));
            }
        }
        for before in ["de", "a"] {
            let [was, is] = [the(said.feminine, before, false), the(now, before, true)];
            put(format!("{was} "), format!("{is} "));
        }
        for (what, which) in TO_DO.iter().filter(|_| main).flat_map(|what| WHICH.map(|which| (what, which))) {
            let [was, is] = [she(said.feminine, which, false), she(now, which, true)];
            for verb in IS_MOSTLY {
                for what in [what.to_string(), capital(what)] {
                    list.put(format!("{what} {was}{from} {verb}"), format!("{what} {is}{new} {verb}"));
                }
            }
        }
    }
}

/// «Pokémon» after what is of them: whatever is said next, it is not of the Pokémon.
fn of_pokemon(list: &mut List, words: &Words, w: &Word) {
    let known = |kind: Kind| words.words.contains_key(&kind);
    let changed = |s: &&str| {
        (known(Kind::Trainer) && s.starts_with("entrenador")) || (known(Kind::Gym) && s.starts_with("gimnasio"))
    };
    for from in POKEMON {
        let new = like(from, w.one.trim());
        for what in OF_POKEMON.iter().filter(|s| !changed(s)) {
            for what in [what.to_string(), capital(what), what.to_uppercase()] {
                list.put(format!("{what} {from}"), format!("{what} {new}"));
            }
        }
        for (kind, them) in [Kind::Trainer, Kind::Gym].into_iter().filter_map(|k| Some((k, words.words.get(&k)?))) {
            let at = Places::of(kind);
            for after in [at.after, at.after_many] {
                list.tie(*from, &new, With { needs: after, sets: after, tied: 0 });
            }
            // «Entrenadores Pokémon novatos»: who is new is not the Pokémon.
            let she = them.feminine.unwrap_or_else(|| sounds_feminine(&them.one));
            for (him, her) in of_several() {
                let to = format!("{new} {}", if she { &her } else { &him });
                list.tie(format!("{from} {him}"), to, With { needs: at.after_many, sets: at.said_many, tied: 0 });
            }
        }
    }
}

/// The other balls are called after this one, and it goes by its last word.
fn balls(list: &mut List, w: &Word, base: Base) {
    let es = base == Base::Castellano;
    let one = w.one.trim();
    let many = w.many.clone().unwrap_or_else(|| plural(one, base));
    let at = Places::of(Kind::Ball);
    // On its own, and after what says how many there are.
    let put = |list: &mut List, from: String, to: String, alone: &str| {
        let several = from.to_lowercase().ends_with('s');
        for needs in [if several { at.many } else { at.one }, 0].into_iter().filter(|needs| es || *needs == 0) {
            let from = if needs == 0 { format!("{alone}{from}") } else { from.clone() };
            let sets = if several { at.after_many } else { at.after };
            list.tie(from, &to, With { needs, sets: if es { sets } else { 0 }, tied: 0 });
        }
    };
    for name in if es { &BALLS[..] } else { &BALLS_EN[..] } {
        // «Extraña», «Sana» and the like do not change: they are names.
        for (from, to) in [("Ball", one), ("Balls", &many)] {
            put(list, format!("{name} {from}"), format!("{name} {}", capital(to)), "");
            put(list, format!("{name} {from}").to_uppercase(), format!("{name} {to}").to_uppercase(), "");
        }
    }
    if !es {
        list.put("BALL CUSHION", format!("{} CUSHION", one.to_uppercase()));
        list.put("Ball Cushion", format!("{} Cushion", capital(one)));
        // What the Pokédex says of two Pokémon that are round: the longest one found in a text is the one that counts.
        list.out.extend(["Ball Whale", "Ball Roll"].map(|s| Entry::new(s, s)));
    }
    let alone: &[(&str, &str)] = if es {
        &[("Ball", one), ("Balls", &many), ("ball", one), ("balls", &many)]
    } else {
        &[("Ball", one), ("Balls", &many), ("BALL", one), ("BALLS", &many)]
    };
    for &(from, to) in alone {
        let new = like(from, to);
        if !es {
            let a = if one.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
            for b in [("a", a), ("the", "the"), ("this", "this"), ("that", "that"), ("your", "your"), ("my", "my")] {
                list.before(b, (from, &new));
            }
        } else if loud(one) && w.feminine.unwrap_or_else(|| sounds_feminine(one)) && !from.ends_with('s') {
            with_el(list, &at, true, from, &new);
        }
        put(list, from.to_string(), new, "~");
    }
}

/// The two things the engine says of the bag alone.
fn the_bag(list: &mut List, w: &Word, base: Base, game: Game) {
    let one = w.one.trim();
    if base != Base::Castellano || w.feminine.unwrap_or_else(|| sounds_feminine(one)) {
        return;
    }
    let at = Places::of(Kind::Bag);
    let with = |needs| With { needs, sets: at.said, tied: 0 };
    list.tie("Pirámide será la que", "Pirámide será el que", with(at.after));
    for from in said(Kind::Bag, base, game).one {
        list.tie(format!("{from}, por favor. La"), format!("{}, por favor. Lo", like(from, one)), with(0));
    }
}

/// As much of a word as fits in the name of a kind of trainer, that can have twelve letters.
pub(super) fn short(word: &str, room: usize) -> String {
    let letters = word.chars().count();
    if letters <= room {
        return word.to_string();
    }
    word.chars().take(room - 1).collect::<String>() + "."
}

/// Whether it is only what goes before one of them, or several: «los», «gran».
fn leads(before: &str) -> bool {
    let one = ONE.iter().chain(&SEVERAL).flat_map(|(him, her, _)| [*him, *her]);
    let all: HashSet<&str> = one.chain(MANY.map(|(same, _)| same)).collect();
    before.split_whitespace().all(|w| all.contains(w.to_lowercase().as_str()))
}

/// Where something that the person writes by hand is, when it is said of one of the things of their world: what goes before
/// it changes with it. «Un Pokémon musculoso», with «Pokémon musculoso» → «Criatura musculosa».
fn of_the_world(swap: &Swap, words: &Words, base: Base, game: Game) -> With {
    let to = swap.to.to_lowercase();
    let sets = words.words.iter().filter(|_| base == Base::Castellano).find_map(|(kind, w)| {
        let (said, at) = (said(*kind, base, game), Places::of(*kind));
        let says = |all: &[&str]| all.iter().any(|from| swap.from.contains(from));
        let one = w.one.trim().to_lowercase();
        let many = w.many.clone().unwrap_or_else(|| plural(&one, base)).to_lowercase();
        // «Duelo de Criaturas» is said of the duel, and so is «duelo Criatura» if it was «combate Pokémon»; but not «gran
        // Criatura».
        let mut every = said.one.iter().chain(said.many);
        let itself = every.any(|from| swap.from.split_once(from).is_some_and(|(before, _)| leads(before)));
        let of = |before: &str| before.split(' ').any(|w| ["de", "del"].contains(&w));
        let heads = |word: &str| {
            to.split_once(word).is_some_and(|(before, rest)| {
                !rest.starts_with(char::is_alphabetic)
                    && (before.is_empty() || (itself && before.ends_with(' ') && !of(before)))
            })
        };
        let several = heads(&many) && (many != one || says(said.many));
        match (says(said.one) || says(said.many), several) {
            (true, true) => Some(at.after_many),
            (true, false) if heads(&one) => Some(at.after),
            _ => None,
        }
    });
    With { sets: sets.unwrap_or(0), ..With::default() }
}

/// Every way the engine says what the person has changed, and what it says now: the longest ones first.
pub(super) fn entries(words: &Words, base: Base, game: Game) -> Vec<Entry> {
    let mut list = List { out: Vec::new(), known: HashSet::new() };
    // What the person writes by hand goes before everything else.
    for swap in &words.others {
        let with = of_the_world(swap, words, base, game);
        for (from, to) in [(swap.from.clone(), swap.to.clone()), (swap.from.to_uppercase(), swap.to.to_uppercase())] {
            if from != to {
                list.tie(from, to, with);
            }
        }
    }
    if let Some(trainer) = words.words.get(&Kind::Trainer) {
        let one = trainer.one.trim();
        if base == Base::Castellano {
            list.put("Entre. Guay", format!("{} Guay", short(&capital(one), 7)));
        } else {
            for from in ["Cooltrainer", "COOLTRAINER"] {
                list.put(from, like(from, &format!("Ace {}", short(&capital(one), 8))));
            }
        }
    }
    for (kind, w) in &words.words {
        word(&mut list, *kind, &said(*kind, base, game), w, base);
        if *kind == Kind::Ball {
            balls(&mut list, w, base);
        }
        if *kind == Kind::Bag {
            // The longest one that is found in a text is the one that counts: these stay as they are.
            list.out.extend(NOT_THE_BAG.map(|s| Entry::new(s, s)));
            the_bag(&mut list, w, base, game);
        }
    }
    if let Some(w) = words.words.get(&Kind::Pokemon).filter(|_| base == Base::Castellano) {
        of_pokemon(&mut list, words, w);
    }
    if words.words.contains_key(&Kind::Pokemon) {
        for (from, to) in OTHERS {
            list.put(from, to);
            // «POKéFLUTE», with its small letter.
            list.put(from.to_uppercase().replace('É', "é"), to.to_uppercase());
        }
    }
    let mut out = list.out;
    super::sort(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_of_them_and_a_woman() {
        let several = |w| plural(w, Base::Castellano);
        for (one, many) in [
            ("Lucerna", "Lucernas"),
            ("Farol", "Faroles"),
            ("Luz", "Luces"),
            ("Bastión", "Bastiones"),
            ("Casa de Luz", "Casas de Luz"),
            ("Lámpara Mágica", "Lámparas Mágicas"),
            ("Atlas", "Atlas"),
        ] {
            assert_eq!(several(one), many);
        }
        assert_eq!(plural("Box", Base::Ingles), "Boxes");
        assert_eq!([hers("Farolero"), hers("Domador"), hers("Guía")], ["Farolera", "Domadora", "Guía"]);
        assert!(sounds_feminine("Posada") && sounds_feminine("Estación") && !sounds_feminine("Cuaderno"));
        for name in ["Alma", "Arca", "Águila", "Hada", "Agua", "Ave de Luz"] {
            assert!(loud(name), "{name}");
        }
        for name in ["Arena", "Aldea", "Abeja", "Agencia", "Criatura", "Acción", "Amistad", "Hermana"] {
            assert!(!loud(name), "{name}");
        }
    }
}
