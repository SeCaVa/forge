# Para quien quiera tocar el código

## Desarrollo

Necesitas Rust, Node.js 22 y, en Linux, las dependencias de Tauri (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`) y `libmgba-dev`.

```sh
npm install
npm run tauri dev      # abre la app
cargo test -p forge-core
npm test
```

`npm run dev` abre solo la interfaz en el navegador, con datos de mentira (figuras de colores, nunca gráficos del juego). Sirve para trabajar en las pantallas, pero **nada se da por bueno hasta probarlo con un proyecto de verdad**:

```sh
# las pruebas del núcleo, también contra un pokeemerald-expansion real (solo lo leen: trabajan sobre una copia)
FORGE_TEST_DECOMP=/ruta/a/pokeemerald-expansion cargo test -p forge-core

# la interfaz en el navegador contra un proyecto real (¡escribe en él! usa una copia)
cargo run -p forge-core --example puente -- 5198 /ruta/a/una/copia/del/proyecto
VITE_FORGE_PUENTE=http://127.0.0.1:5198 npm run dev
```

El puente no compila el juego: su «Crear el juego» solo deja escritos los archivos del motor, para poder revisarlos.

Quien sí lo compila es `prueba_completa`, que hace de persona que usa la app, sin ventana: sobre una copia del motor pasa por las etapas, crea lugares, gente y gráficos propios con las mismas funciones que usa la app, **compila el juego** después de cada parte y lo arranca. También comprueba que un proyecto sin tocar, y uno devuelto a «como el juego original», dan el mismo juego que el motor, byte a byte. Hay una excepción: si se ha hecho el juego con algún mapa cambiado y al lado queda una partida guardada (`.sav`), sigue puesto lo que hace que al continuarla se vea el mapa como es ahora (`forge/partidas_vigiladas.txt` lo recuerda).

```sh
cargo run --release -p forge-core --example prueba_completa -- /ruta/a/una/copia/del/motor emerald
# sin compilar: solo deja escritos los archivos del motor
cargo run --release -p forge-core --example prueba_completa -- /ruta/a/una/copia/del/motor emerald --solo-preparar
```

Las comprobaciones de GitHub («CI» y «Juego») hacen esto mismo en máquinas limpias, pero **solo se lanzan a mano**, desde la pestaña Actions: ninguna subida gasta minutos. Antes de subir algo se pasan aquí las pruebas.

Estructura:

- `crates/forge-core/`: núcleo en Rust (entorno, proyecto, compilación, mapas, escenas, sprites, comprobación de arranque, parches BPS).
- `src-tauri/`: la app de escritorio (comandos que llaman al núcleo).
- `src/`: interfaz en React. Los textos están en `src/locales/es.json` y `en.json`, y los de la guía, en `src/locales/guia.es.json` y `guia.en.json` (cómo está montada, en `src/lib/guide.ts`). Los bloques de escena, en `src/scene/`.
- `tools/arranque/`: comprobación de arranque sin ventana con libmgba, derivada de gbarun.

## El instalador de Windows

Se hace en Linux, sin Windows y sin GitHub (hacen falta `nsis` y `gcc-mingw-w64-x86-64-win32`):

```sh
rustup target add x86_64-pc-windows-gnu
CARGO_PROFILE_RELEASE_STRIP=true npx tauri build --bundles nsis --target x86_64-pc-windows-gnu
# queda en target/x86_64-pc-windows-gnu/release/bundle/nsis/
```

Antes de publicarlo se instala en un Windows de verdad y se crea un juego con él.

## Publicar una versión

Las copias publicadas saben dónde mirar si hay otra más nueva y comprueban que es de Forge con una clave. La privada no sale del ordenador de quien publica, y quien la pierda no puede volver a actualizar las copias que ya están instaladas.

```sh
# una sola vez, y a guardar bien: la privada y, al lado, la pública (.pub)
npx tauri signer generate -w forge.key

# el instalador, como arriba, pero con la dirección y la clave pública dentro
export GITHUB_REPOSITORY=SeCaVa/forge FORGE_CLAVE_PUBLICA="$(cat forge.key.pub)"
node tools/publicar/publicada.mjs > publicada.json
CARGO_PROFILE_RELEASE_STRIP=true npx tauri build --bundles nsis --target x86_64-pc-windows-gnu --config publicada.json

# donde esté la clave privada: deja la firma al lado del instalador (.sig)
npx tauri signer sign -f forge.key --app-version X.Y.Z "SeCaVa Forge_X.Y.Z_x64-setup.exe"

# el instalador con su nombre y latest.json, que es lo que leen las copias instaladas: las dos cosas van en la versión
NOVEDADES="Qué trae" node tools/publicar/aviso.mjs carpeta-del-instalador salida
```

En GitHub la versión no se marca como «pre-release»: `releases/latest` no las cuenta, y las copias instaladas no la verían.

## Idiomas

Forge está en castellano y en inglés. De primeras usa el de tu ordenador (inglés si no es ninguno de los dos), y se cambia en «Ajustes», al momento. Cada texto está en los dos ficheros de `src/locales/`; `src/languages.test.ts` avisa si falta alguno, si se ha quedado sin traducir o si hay uno escrito a mano en el código.

El idioma del juego es otra cosa: se elige al crear el proyecto. Los nombres de Pokémon, objetos, movimientos, personajes y sitios salen siempre en el idioma de Forge (Poción o Potion), con el que tienen en el juego al lado si es distinto, y se encuentran por los dos. Lo que escribes tú y lo que ya dice el juego no se traducen, y las frases de ejemplo que propone Forge van en el idioma del juego. El núcleo da cada nombre en los dos idiomas (`name` y `name_en`) y la interfaz elige en un solo sitio, `src/lib/tongue.ts`.

Las tablas de nombres salen de [PokéAPI](https://github.com/PokeAPI/pokeapi) ([licencia](../tools/nombres_es/LICENCIA-POKEAPI.md)) y del propio motor, y se regeneran con `tools/nombres_es/generar.py` y `tools/nombres_es/ingles.py`.
