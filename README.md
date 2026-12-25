# SeCaVa Forge

**Forja tu propio juego de GBA sin escribir código.**

SeCaVa Forge es un programa libre y gratuito para Windows con el que haces tu propio hackrom de tercera generación, partiendo de Pokémon Esmeralda o de Rojo Fuego. Todo se hace desde una ventana y paso a paso: mapas, historia, personajes, combates, criaturas inventadas, dibujos, música, menús, intro y créditos. Está en castellano y en inglés, y el juego de base también puede ser en castellano.

> **Versión experimental (0.1.3).** Está en pruebas y puede fallar: guarda copias (Forge también las hace solo) y, si algo va mal, cuéntalo en [Issues](../../issues) o en el [Discord](https://discord.gg/d4DGHYJeFh).

## Descargar

1. Baja el instalador de la [última versión](../../releases/latest): es el archivo `.exe`.
2. Ábrelo. Como el programa es nuevo, Windows puede avisar de que no lo conoce: pulsa «Más información» y «Ejecutar de todas formas».
3. Dentro de Forge, entra en **Preparar mi PC** y pulsa el botón. Instala las herramientas que usa, dentro de Ubuntu (WSL). Se hace una vez, pero quédate delante: Windows te pide permiso y puede pedirte reiniciar; si lo hace, abre Forge otra vez y vuelve a pulsar el botón. Una barra te enseña por dónde va y cuánto le falta.

Cuando salga una versión nueva, Forge te avisa al abrirse y se pone con un clic. Tus proyectos se quedan como están.

**Qué necesitas:** Windows 10 u 11 y conexión a internet. Las herramientas ocupan varios GB, y cada proyecto, cerca de 1 GB cuando ya se ha compilado. Para jugar en el ordenador, un emulador de GBA, como [mGBA](https://mgba.io): dile a Forge cuál es en **Ajustes**, en «Emulador para jugar», y pulsa «Guardar». Y el día que quieras compartir tu juego, tu propia copia del original, la versión americana (USA), que también se pone en **Ajustes**. Para crear y probar no hace falta.

## Tu primer juego en cuatro pasos

1. **Empezar un juego nuevo:** dices cómo se llama, si partes de Esmeralda o de Rojo Fuego y si el juego de base va en castellano o en inglés. Forge descarga el motor.
2. **Paso a paso:** tu juego por etapas, en el orden en que se juega. En cada una eliges **como el juego original** o **a tu manera**. Lo que no tocas se queda como estaba.
3. **Probar:** Forge crea el juego y lo abre en tu emulador, desde el principio, desde una casilla o desde el momento de la historia que quieras.
4. **Compartir:** crea el parche `.bps`, que es lo único que se reparte.

¿No sabes por dónde seguir? La **Guía** de la barra de la izquierda lo cuenta todo en capítulos cortos, y el **«?»** de cada ventana abre el trozo que toca.

## Qué puedes hacer

| | |
| --- | --- |
| **Portada, intro y créditos** | Tu logo, tu fondo, tus letras y tu música; una intro y un final hechos por ti, escena a escena. |
| **Comienzo** | La charla del profesor con tus palabras, o sin profesor. Empiezas donde quieras. |
| **Historia y escenas** | Capítulos, personajes que hablan, dan, venden, curan, cortan el paso o combaten, y escenas con bloques que se leen como frases. |
| **Mapas** | Crearlos, pintarlos, unir puertas, conectar rutas y cambiar su tamaño, con las piezas del juego o con las tuyas. |
| **Pokémon** | Inventar los tuyos, cambiar los del juego y elegir quién sale en la Pokédex y en qué orden. |
| **Movimientos, objetos, tiendas y medallas** | Los del juego, cambiados, y otros inventados por ti. |
| **Dibujos** | Un editor punto a punto para criaturas, personas, objetos, piezas de mapa, portada y escenas. También vale una imagen que ya tengas. |
| **Movimiento** | Cómo se mueve cada Pokémon al salir a combatir, y cosas de los mapas que se mueven solas: un molino, una hoguera, una bandera. Dibujadas a mano, animadas por Forge o sacadas de un GIF. |
| **Música y sonidos** | Oír lo que suena, traer tus canciones (MIDI o audio) y cambiar los gritos. |
| **Tu mundo** | Cómo se llaman las cosas en todo el juego, también en los letreros dibujados; tus clases de entrenador y tus fondos de combate. |
| **Reglas y menús** | Dificultad, límite de nivel, experiencia, opciones, colores y palabras de cada menú. |
| **Copias** | Volver a como estaba el proyecto ayer, o guardarlo en un archivo para llevártelo a otro ordenador. |

Con todo detalle, en [docs/FUNCIONES.md](docs/FUNCIONES.md).

## Cómo funciona

Forge es una capa fácil encima de herramientas libres que ya existen: el motor [pokeemerald-expansion](https://github.com/rh-hideout/pokeemerald-expansion) y su [traducción al castellano](https://github.com/SeCaVa/pokeemerald-expansion-castellano), el formato de mapas de [Porymap](https://github.com/huderlem/porymap) y los bloques de [Blockly](https://github.com/google/blockly). Tu proyecto sigue siendo un decomp normal, así que también puedes abrirlo con Porymap.

¿Quieres tocar el código de Forge? Empieza por [docs/DESARROLLO.md](docs/DESARROLLO.md).

## Aviso legal

Forge está pensado para que puedas crear y compartir tu hackrom sin meterte en líos:

- **Forge no incluye el juego.** Ni este repositorio ni el instalador llevan ROMs, código del juego, gráficos, música ni sus diálogos. Lo que sí llevan son listas de nombres (de Pokémon, objetos, movimientos, personajes y lugares), para enseñártelos en castellano y en inglés.
- **El motor se descarga en tu PC.** Al crear un proyecto, Forge descarga [pokeemerald-expansion](https://github.com/rh-hideout/pokeemerald-expansion) desde su repositorio original, o su [traducción al castellano](https://github.com/SeCaVa/pokeemerald-expansion-castellano) desde el suyo, igual que si lo hicieras tú a mano. Los gráficos y la música oficiales que usa tu juego salen de ahí y se quedan en tu ordenador.
- **Créditos de tu juego.** Acuérdate de nombrar a RHH por pokeemerald-expansion y, si partes del juego en castellano, la «Traducción al castellano de SeCaVa».
- **Tú pones la ROM original.** Para crear el parche necesitas tu propia copia legal de Pokémon Esmeralda (USA) o Rojo Fuego (USA). Solo se lee para calcular el parche y nunca se copia ni se envía a ningún sitio.
- **Se comparte solo el parche.** Forge exporta un archivo `.bps`, que contiene únicamente las diferencias. Cada jugador lo aplica sobre su propia ROM, como con cualquier hackrom.
- **Nunca repartas la ROM compilada (`.gba`)** ni ROMs originales: contienen el juego de Nintendo.
- Tus gráficos, fakemon, mapas y textos propios son tuyos.

Proyecto de fans sin ánimo de lucro, sin relación con Nintendo, Creatures Inc. ni GAME FREAK Inc. Pokémon y sus nombres son marcas registradas de sus respectivos dueños.

## Licencia

[GPL-3.0-or-later](LICENSE). Puedes usarlo, estudiarlo, compartirlo y mejorarlo; las versiones modificadas deben seguir siendo libres.

## Apoya el proyecto

- Ko-fi: https://ko-fi.com/secava
- Patreon: https://www.patreon.com/secava
- GitHub Sponsors: https://github.com/sponsors/SeCaVa
