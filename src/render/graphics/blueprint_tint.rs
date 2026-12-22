//! Turns a picture into its blueprint: the floor painted round the thing
//! cut away, the rest bluish grey and partly see-through.

use crate::render::graphics::sprite_loader::Sprite;

/// How see-through a blueprint is by itself.
const ALPHA: u8 = 205;

/// Make `picture` a blueprint. Its pixels that are `floor`'s own are cut
/// out, unless that leaves nothing (the floor's own blueprint).
pub fn make_blueprint(picture: &mut Sprite, floor: Option<&Sprite>) {
    let same_size = |f: &&Sprite| (f.width(), f.height()) == (picture.width(), picture.height());
    let floor = floor
        .filter(same_size)
        .map(Sprite::as_bytes)
        .filter(|f| *f != picture.as_bytes());
    let floor = floor.map(<[u8]>::to_vec);
    let (pixels, _) = picture.pixels_mut().as_chunks_mut::<4>();
    for (i, px) in pixels.iter_mut().enumerate() {
        let of_floor = floor
            .as_ref()
            .is_some_and(|f| f[i * 4..i * 4 + 4] == px[..]);
        if of_floor || px[3] == 0 {
            px.fill(0);
            continue;
        }
        // As bright as it was, lifted a little so dark parts still show.
        let grey = (u32::from(px[0]) * 30 + u32::from(px[1]) * 59 + u32::from(px[2]) * 11) / 100;
        let mix = |own: u8, tint: u32| {
            let tinted = tint * (70 + grey * 185 / 255) / 255;
            ((tinted * 4 + u32::from(own)) / 5) as u8
        };
        *px = [mix(px[0], 150), mix(px[1], 195), mix(px[2], 245), ALPHA];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_goes_and_the_thing_turns_bluish() {
        let floor = Sprite::new_test(2, 1, 220, 215, 200, 255);
        let mut thing = Sprite::new_test_fn(2, 1, |x, _| {
            if x == 0 {
                [220, 215, 200, 255]
            } else {
                [200, 60, 60, 255]
            }
        });
        make_blueprint(&mut thing, Some(&floor));
        let px = thing.as_bytes();
        assert_eq!(px[..4], [0; 4], "the floor is cut away");
        assert!(px[6] > px[4], "more blue than red: {px:?}");
        assert_eq!(px[7], ALPHA);
        let mut plate = floor.clone();
        make_blueprint(&mut plate, Some(&floor));
        assert_eq!(plate.as_bytes()[3], ALPHA, "a floor's own stays whole");
    }
}
