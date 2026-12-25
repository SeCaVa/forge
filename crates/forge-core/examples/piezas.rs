//! Draws the whole things Forge offers to paint a map with, to look at them:
//!
//!     cargo run -p forge-core --example piezas -- <project> <map> <out.png>
//!
//! Nothing in the project is changed.

use forge_core::host::Host;
use forge_core::map;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(root), Some(name), Some(out)) = (args.first(), args.get(1), args.get(2)) else {
        eprintln!("uso: piezas <proyecto> <mapa> <salida.png>");
        std::process::exit(2);
    };
    let p = map::palette(&Host::Native, root, name).expect("mapa");
    // The palette picture, to copy each tile from.
    let mut reader = png::Decoder::new(std::io::Cursor::new(&p.png)).read_info().expect("png");
    let mut sheet = vec![0; reader.output_buffer_size().expect("png")];
    let info = reader.next_frame(&mut sheet).expect("png");
    let sw = info.width as usize;
    let entry_of: std::collections::HashMap<u16, usize> = p.ids.iter().enumerate().map(|(e, &id)| (id, e)).collect();

    // On shelves, with a gap of 8 px around each piece.
    const W: usize = 960;
    let (mut x, mut y, mut shelf) = (8, 8, 0);
    let mut spots = Vec::new();
    for piece in &p.pieces {
        let (w, h) = (piece.width * 16, piece.height * 16);
        if x + w + 8 > W {
            x = 8;
            y += shelf + 8;
            shelf = 0;
        }
        spots.push((x, y));
        x += w + 8;
        shelf = shelf.max(h);
    }
    let height = y + shelf + 8;
    let mut img = vec![40u8; W * height * 4];
    for px in img.chunks_exact_mut(4) {
        px[3] = 255;
    }
    for (piece, &(ox, oy)) in p.pieces.iter().zip(&spots) {
        for (i, &b) in piece.blocks.iter().enumerate() {
            let (cx, cy) = (ox + (i % piece.width) * 16, oy + (i / piece.width) * 16);
            if b < 0 {
                continue;
            }
            let Some(&e) = entry_of.get(&((b & 0x3FF) as u16)) else { continue };
            let (sx, sy) = ((e % p.columns) * 16, (e / p.columns) * 16);
            for row in 0..16 {
                let from = ((sy + row) * sw + sx) * 4;
                let to = ((cy + row) * W + cx) * 4;
                img[to..to + 64].copy_from_slice(&sheet[from..from + 64]);
            }
        }
    }
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, W as u32, height as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().expect("png").write_image_data(&img).expect("png");
    }
    std::fs::write(out, bytes).expect("salida");
    let doors = p.pieces.iter().filter(|x| x.door).count();
    let local = p.pieces.iter().filter(|x| x.local).count();
    println!("{} piezas · {doors} con puerta · {local} del sitio · {:?}", p.pieces.len(), p.tilesets);
    for (n, x) in p.pieces.iter().enumerate() {
        println!("{n:3} {}x{} puerta={} sitio={} veces={}", x.width, x.height, x.door, x.local, x.times);
    }
}
