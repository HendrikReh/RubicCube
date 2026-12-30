use cube::*;

#[test]
fn compact_conversion_follows_the_centres() {
    for s in ["x", "y z", "M", "E S Rw D", "B Lw R y F"] {
        let c = Cube::from_sequence(&parse_sequence(s).unwrap());
        assert_eq!(CubieCube::from_cube(&c), CubieCube::from_cube(&c.normalized()), "{s}");
    }
}

#[test]
fn conjugation_preserves_piece_indices() {
    let frame = Rot::quarter_turns(Axis::Y, 1);
    let seq = parse_sequence("Rw U M F'").unwrap();
    let renamed: Vec<_> = seq.iter().map(|t| t.rotated(&frame)).collect();
    assert_eq!(Cube::from_sequence(&seq).conjugated(&frame), Cube::from_sequence(&renamed));
}

#[test]
fn every_signed_face_count_is_safe() {
    for q in i8::MIN..=i8::MAX {
        assert_eq!(Turn::face(Face::R, q).is_none(), q % 4 == 0);
    }
}

#[test]
fn all_and_only_notated_selections_round_trip() {
    for mask in 0..=u8::MAX {
        let layers = Layers::try_from(mask);
        assert_eq!(layers.is_ok(), matches!(mask, 1 | 2 | 3 | 4 | 6 | 7));
        let Ok(layers) = layers else { continue };
        for axis in Axis::ALL {
            for q in i8::MIN..=i8::MAX {
                let Some(t) = Turn::new(axis, layers, q) else {
                    assert_eq!(q % 4, 0);
                    continue;
                };
                assert_ne!(q % 4, 0);
                assert_eq!(t.to_string().parse(), Ok(t));
                assert_eq!(t.rotation(), Rot::quarter_turns(axis, q));
                assert_eq!(t.remaining_after(t), None);
                assert!(!t.contains_layer(i8::MIN));
                assert!(!t.contains_layer(i8::MAX));
            }
        }
    }
}

#[test]
fn raw_compact_coordinates_must_be_reachable() {
    let c = CubieCube::SOLVED;
    let (cp, co, ep, eo) = (*c.corner_perm(), *c.corner_twist(), *c.edge_perm(), *c.edge_flip());
    let make = CubieCube::try_from_parts;
    assert_eq!(make(cp, co, ep, eo), Ok(c));
    for n in [1, 8, 255] {
        let mut bad = cp;
        bad[0] = n;
        assert_eq!(make(bad, co, ep, eo), Err(InvalidState::Corners));
        let mut bad = ep;
        bad[0] = n;
        assert_eq!(make(cp, co, bad, eo), Err(InvalidState::Edges));
        let mut bad = co;
        bad[0] = n;
        assert_eq!(make(cp, bad, ep, eo), Err(InvalidState::Twist));
        let mut bad = eo;
        bad[0] = n;
        assert_eq!(make(cp, co, ep, bad), Err(InvalidState::Flip));
    }
    let mut odd = ep;
    odd.swap(1, 2);
    assert_eq!(make(cp, co, odd, eo), Err(InvalidState::Parity));
    let mut rng = fastrand::Rng::with_seed(73);
    for _ in 0..1000 {
        let c = CubieCube::random(&mut rng);
        assert_eq!(
            make(*c.corner_perm(), *c.corner_twist(), *c.edge_perm(), *c.edge_flip()),
            Ok(c)
        );
    }
}

#[test]
fn rotations_are_exactly_the_24_right_handed_frames() {
    let mut accepted = 0;
    for mut n in 0..3usize.pow(9) {
        let rows = std::array::from_fn(|_| {
            std::array::from_fn(|_| {
                let x = (n % 3) as i8 - 1;
                n /= 3;
                x
            })
        });
        if let Ok(rotation) = Rot::try_from(rows) {
            assert_eq!(rotation.after(&rotation.inverse()), Rot::IDENTITY);
            assert_eq!(*rotation.rows(), rows);
            accepted += 1;
        }
    }
    assert_eq!(accepted, 24);
    assert!(Rot::try_from([[i8::MIN; 3]; 3]).is_err());
    assert!(Rot::try_from([[1, 0, 0], [0, 1, 0], [0, 0, -1]]).is_err());
}

#[test]
fn invalid_queries_return_absence() {
    let c = Cube::solved();
    for faces in [&[][..], &[Face::F, Face::B], &[Face::L, Face::L], &[Face::U; 255]] {
        assert_eq!(cell_of(faces), None);
        assert!(c.piece(faces).is_none());
    }
    assert_eq!(Face::from_normal([1, 1, 0]), None);
    assert!(c.cubie_at([0; 3]).is_none());
    assert_eq!(c.facelet(Face::D, usize::MAX, 0), None);
    assert_eq!(c.cubies().len(), 26);
}

#[test]
fn logical_moves_are_invariant_under_renaming_and_inverse() {
    for (s, n) in
        [("", 0), ("x y2 z'", 0), ("U2", 1), ("S M2 E'", 3), ("Lw2 r B'", 3), ("R2 x M' Fw y2", 3)]
    {
        let seq = parse_sequence(s).unwrap();
        assert_eq!(move_count(&seq), n);
        assert_eq!(move_count(&inverse_sequence(&seq)), n);
        for axis in Axis::ALL {
            let by = Rot::quarter_turns(axis, 1);
            let rotated: Vec<_> = seq.iter().map(|t| t.rotated(&by)).collect();
            assert_eq!(move_count(&rotated), n);
        }
    }
}
