//! The situation a test starts in, for the engine: a file of Forge's own with one function, called at the end of what
//! the engine does for a new game. It is there only in the build of the test (see [`crate::hooks`]).

use crate::error::{ForgeError, Result};
use crate::hooks::constant;
use std::fmt::Write;

/// Forge's own file of the engine's code. Any other build takes it away.
pub const FILE: &str = "src/forge_situacion.c";

/// What a test puts in the game that has just begun. The names are the engine's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Situation {
    /// The Pokémon a new game starts with is not in this one.
    pub no_first_mon: bool,
    pub mons: Vec<Companion>,
    pub money: Option<u32>,
    pub items: Vec<(String, u32)>,
    /// Trainers who have already lost.
    pub beaten: Vec<String>,
    /// Marks that are put and marks that are not.
    pub on: Vec<String>,
    pub off: Vec<String>,
    pub vars: Vec<(String, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Companion {
    pub species: String,
    pub level: u8,
    /// Empty: the ones of its level.
    pub moves: Vec<String>,
}

impl Situation {
    /// Whether there is nothing to put.
    pub fn is_nothing(&self) -> bool {
        *self == Situation { no_first_mon: self.no_first_mon, ..Situation::default() }
    }

    /// Refuses what would not compile.
    pub(crate) fn check(&self) -> Result<()> {
        // The marks and counters nothing uses are named after their number: `FLAG_UNUSED_0x020`.
        let named = |id: &str, prefix: &str| constant(&id.replacen("_0x", "_0X", 1), prefix);
        let mut all: Vec<(&String, &str)> = Vec::new();
        for m in &self.mons {
            all.push((&m.species, "SPECIES_"));
            all.extend(m.moves.iter().map(|id| (id, "MOVE_")));
        }
        all.extend(self.items.iter().map(|(id, _)| (id, "ITEM_")));
        all.extend(self.beaten.iter().map(|id| (id, "TRAINER_")));
        all.extend(self.on.iter().chain(&self.off).map(|id| (id, "FLAG_")));
        all.extend(self.vars.iter().map(|(id, _)| (id, "VAR_")));
        match all.into_iter().find(|(id, prefix)| !named(id, prefix)) {
            Some((id, _)) => Err(ForgeError::new("moment_bad", id.clone())),
            None => Ok(()),
        }
    }

    /// The file. Lists that end in a row of nothing, so an empty one is a list too, and with names the linker tells,
    /// so that they can be looked for in the game.
    pub(crate) fn code(&self) -> String {
        let mut s = String::from(HEAD);
        let mut list = |kind: &str, name: &str, rows: Vec<String>, end: &str| {
            let _ = writeln!(s, "const {kind} gForgeSituacion{name}[] =\n{{");
            for row in rows {
                let _ = writeln!(s, "    {row},");
            }
            let _ = writeln!(s, "    {end}\n}};");
        };
        let mons = self.mons.iter().map(|m| format!("{{{}, {}, {{{}}}}}", m.species, m.level, moves(&m.moves)));
        list("struct ForgeCompanero", "Equipo", mons.collect(), "{SPECIES_NONE}");
        let pairs = |rows: &[(String, u32)]| rows.iter().map(|(id, n)| format!("{{{id}, {n}}}")).collect();
        list("struct ForgePar", "Bolsa", pairs(&self.items), "{ITEM_NONE}");
        let vars: Vec<(String, u32)> = self.vars.iter().map(|(id, n)| (id.clone(), u32::from(*n))).collect();
        list("struct ForgePar", "Contadores", pairs(&vars), "{0}");
        list("u16", "Vencidos", self.beaten.clone(), "TRAINER_NONE");
        list("u16", "MarcasPuestas", self.on.clone(), "0");
        list("u16", "MarcasQuitadas", self.off.clone(), "0");
        let money = self.money.map(|n| format!("    SetMoney(&gSaveBlock1Ptr->money, {n});\n")).unwrap_or_default();
        s + &BODY.replacen("    // DINERO\n", &money, 1)
    }
}

/// The four of a Pokémon, or none when it knows the ones of its level.
fn moves(ids: &[String]) -> String {
    let four = (0..super::MOVES_MAX).map(|n| ids.get(n).map_or("MOVE_NONE", String::as_str));
    four.collect::<Vec<_>>().join(", ")
}

const HEAD: &str = r#"// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.
// La situación en la que empieza una prueba de «Probar aquí». El juego que se exporta no lleva este archivo.
#include "global.h"
#include "forge.h"
#include "battle_setup.h"
#include "event_data.h"
#include "item.h"
#include "money.h"
#include "pokemon.h"
#include "script_pokemon_util.h"
#include "constants/flags.h"
#include "constants/items.h"
#include "constants/moves.h"
#include "constants/opponents.h"
#include "constants/species.h"
#include "constants/vars.h"

struct ForgeCompanero
{
    u16 especie;
    u16 nivel;
    u16 movimientos[MAX_MON_MOVES];
};

struct ForgePar
{
    u16 que;
    u16 cuanto;
};

"#;

const BODY: &str = r#"
// Lo último que hace el motor al empezar una partida nueva: aquí ya está todo a cero.
void ForgeSituacion(void)
{
    u32 i, j;

    // DINERO
    for (i = 0; gForgeSituacionEquipo[i].especie != SPECIES_NONE; i++)
    {
        const struct ForgeCompanero *uno = &gForgeSituacionEquipo[i];
        u32 sitio = CalculatePlayerPartyCount();

        if (sitio >= PARTY_SIZE)
            break;
        ScriptGiveMon(uno->especie, uno->nivel, ITEM_NONE);
        // Sin movimientos elegidos sabe los de su nivel.
        for (j = 0; uno->movimientos[0] != MOVE_NONE && j < MAX_MON_MOVES; j++)
            SetMonMoveSlot(&gPlayerParty[sitio], uno->movimientos[j], j);
    }
    for (i = 0; gForgeSituacionBolsa[i].que != ITEM_NONE; i++)
        AddBagItem(gForgeSituacionBolsa[i].que, gForgeSituacionBolsa[i].cuanto);
    for (i = 0; gForgeSituacionVencidos[i] != TRAINER_NONE; i++)
        SetTrainerFlag(gForgeSituacionVencidos[i]);
    for (i = 0; gForgeSituacionMarcasPuestas[i] != 0; i++)
        FlagSet(gForgeSituacionMarcasPuestas[i]);
    for (i = 0; gForgeSituacionMarcasQuitadas[i] != 0; i++)
        FlagClear(gForgeSituacionMarcasQuitadas[i]);
    for (i = 0; gForgeSituacionContadores[i].que != 0; i++)
        VarSet(gForgeSituacionContadores[i].que, gForgeSituacionContadores[i].cuanto);
}
"#;
