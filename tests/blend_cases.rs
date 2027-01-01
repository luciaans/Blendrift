use approx::assert_abs_diff_eq;
use blendrift::domain::*;
use std::time::{Duration, Instant};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn data() -> Result<Vec<Stockpile>, blendrift::io::ImportError> {
    blendrift::io::import("samples/stockpile.csv")
}

fn target() -> Target {
    Target {
        minimize_cost: false,
        tolerance_pct: None,
        basis: Basis::Wet,
        tonnes: 1000.,
        al_min: 47.,
        si_max: 6.,
        fe_max: None,
        water_max: None,
        margin: Quality::default(),
    }
}

#[test]
fn biaya_minimum_wmt() -> TestResult {
    let mut p = blendrift::io::import("samples/costs.csv")?;
    let t = Target {
        minimize_cost: true,
        ..target()
    };
    let b = optimize(&p, &t)?;
    assert_abs_diff_eq!(b.amounts[0], 700., epsilon = 1e-6);
    assert_eq!(b.cost(&p), Some(13000.));
    let plan = integer_trips(&p, &t, 30., false)?;
    assert_eq!(plan.counts, [23, 10]);
    assert_eq!(plan.blend.cost(&p), Some(12900.));
    p[0].cost_per_wmt = Some(30.);
    assert_eq!(integer_trips(&p, &t, 30., false)?.counts, [16, 17]);
    p[1].cost_per_wmt = None;
    assert!(optimize(&p, &t).is_err());
    assert!(integer_trips(&p, &t, 30., false).is_err());
    assert!(optimize(&p, &target())?.cost(&p).is_none());
    Ok(())
}

#[test]
fn biaya_minimum_dmt() -> TestResult {
    let mut p = blendrift::io::import("samples/costs.csv")?;
    p[0].max_take_t = None;
    let t = Target {
        minimize_cost: true,
        basis: Basis::Dry,
        tonnes: 850.,
        ..target()
    };
    let b = optimize(&p, &t)?;
    assert_abs_diff_eq!(b.amounts[0], 850. / 0.9, epsilon = 1e-6);
    let plan = integer_trips(&p, &t, 30., false)?;
    assert_eq!(plan.delta_t, -1.);
    assert_eq!(plan.counts, [27, 5]);
    assert_eq!(plan.blend.cost(&p), Some(11100.));
    p[0].cost_per_wmt = Some(40.);
    assert_eq!(integer_trips(&p, &t, 30., false)?.counts, [19, 14]);
    Ok(())
}

#[test]
fn toleransi_tonase() -> TestResult {
    let mut t = Target {
        tonnes: 10000.,
        tolerance_pct: Some(0.5),
        ..target()
    };
    let mut b = blend(&data()?, &[500., 500.])?;
    for (mass, status) in [
        (9930., Tonnage::Short),
        (9949.9999, Tonnage::Short),
        (9950., Tonnage::Within),
        (9990., Tonnage::Within),
        (10020., Tonnage::Within),
        (10050., Tonnage::Within),
        (10050.0001, Tonnage::Over),
        (10080., Tonnage::Over),
    ] {
        b.wet_t = mass;
        assert_eq!(t.tonnage(&b), Some(status));
    }
    t.basis = Basis::Dry;
    t.tonnes = 850.;
    t.tolerance_pct = Some(0.);
    assert_eq!(t.tonnage(&b), Some(Tonnage::Within));
    for invalid in [-1., 100.1, f64::NAN, f64::INFINITY] {
        t.tolerance_pct = Some(invalid);
        assert!(t.validate().is_err());
    }
    Ok(())
}

fn displayed(value: f64, expected: f64) {
    assert_eq!(format!("{value:.2}"), format!("{expected:.2}"));
}

#[test]
fn maksimum_stok_dan_batas_mutu() -> TestResult {
    let piles = data()?;
    let mut t = target();
    assert_eq!(maximum(&piles, &t)?.amounts, [1000., 1000.]);
    t.al_min = 48.;
    // 900 dry tonnes of A carry 2 points of surplus. B costs 4 points per dry tonne.
    let result = maximum(&piles, &t)?;
    assert_abs_diff_eq!(result.wet_t, 1562.5, epsilon = 1e-6);
    assert_abs_diff_eq!(result.amounts[1], 562.5, epsilon = 1e-6);
    assert_abs_diff_eq!(result.quality.al, 48., epsilon = 1e-6);
    t.tonnes = result.wet_t + 0.01;
    assert!(matches!(optimize(&piles, &t), Err(Error::Infeasible(_))));
    t = target();
    t.margin.al = 0.5;
    assert_abs_diff_eq!(
        maximum(&piles, &t)?.wet_t,
        1000. + 900. * 2.5 / (3.5 * 0.8),
        epsilon = 1e-6
    );
    t = target();
    t.si_max = 5.;
    assert_abs_diff_eq!(maximum(&piles, &t)?.wet_t, 1562.5, epsilon = 1e-6);
    t.fe_max = Some(10.5);
    assert_abs_diff_eq!(maximum(&piles, &t)?.wet_t, 1375., epsilon = 1e-6);
    t.water_max = Some(12.);
    assert_abs_diff_eq!(maximum(&piles, &t)?.wet_t, 1250., epsilon = 1e-6);
    Ok(())
}

#[test]
fn maksimum_tanpa_campuran_dan_stok_kecil() -> TestResult {
    let mut piles = data()?;
    let mut t = target();
    t.al_min = 51.;
    assert!(maximum(&piles, &t).is_err());
    t.al_min = 50.;
    piles[0].tonase_basah_t = 0.001;
    piles[1].tonase_basah_t = 0.002;
    assert_abs_diff_eq!(maximum(&piles, &t)?.wet_t, 0.001, epsilon = 1e-12);
    piles[0].tonase_basah_t = 0.;
    piles[1].tonase_basah_t = 0.;
    assert!(maximum(&piles, &t).is_err());
    Ok(())
}

#[test]
fn rit_utuh_maksimum_dan_target_tetap() -> TestResult {
    let p = data()?;
    let mut t = target();
    let fixed = integer_trips(&p, &t, 30., false)?;
    assert_eq!(fixed.counts, [16, 17]);
    assert_eq!(fixed.delta_t, -10.);
    t.al_min = 48.;
    t.tonnes = maximum(&p, &t)?.wet_t;
    assert!(integer_trips(&p, &t, 30., false).is_err());
    let plan = integer_trips(&p, &t, 30., true)?;
    assert!(plan.passed && plan.optimized);
    assert_eq!(plan.counts, [33, 18]);
    assert_eq!(plan.blend.wet_t, 1530.);
    assert_eq!(plan.delta_t, -32.5);
    assert!(restore_integer_trips(&p, &t, 30., true, vec![33, 19]).is_err());
    assert!(restore_integer_trips(&p, &t, 30., true, vec![34, 17]).is_err());
    assert!(integer_trips(&p, &t, 2000., true).is_err());
    Ok(())
}

#[test]
fn rit_utuh_desimal() -> TestResult {
    let mut p = data()?;
    p[0].tonase_basah_t = 0.3;
    p[1].tonase_basah_t = 0.09;
    let t = Target {
        tonnes: 0.3,
        ..target()
    };
    let plan = integer_trips(&p, &t, 0.1, true)?;
    assert_eq!(plan.counts, [3, 0]);
    assert_eq!(plan.blend.wet_t, 0.3);
    Ok(())
}

#[test]
fn rit_utuh_sandai_sesuai_enumerasi() -> TestResult {
    let p = blendrift::io::import("samples/sandai.csv")?;
    let t = Target {
        minimize_cost: false,
        tolerance_pct: None,
        basis: Basis::Wet,
        tonnes: 2100.,
        al_min: 50.,
        si_max: 5.5,
        water_max: Some(15.),
        ..target()
    };
    let plan = integer_trips(&p, &t, 30., false)?;
    assert_eq!(plan.counts.iter().sum::<u64>(), 70);
    assert!(plan.passed);
    let mut best = f64::INFINITY;
    for a in 0..=70 {
        for b in 0..=70 - a {
            let loads = [a, b, 70 - a - b].map(|v| v as f64 * 30.);
            if let Ok(r) = blend(&p, &loads)
                && gaps(&t, r.quality).is_empty()
            {
                best = best.min(r.dry_t * (r.quality.al - t.al_min));
            }
        }
    }
    assert_abs_diff_eq!(
        plan.blend.dry_t * (plan.blend.quality.al - t.al_min),
        best,
        epsilon = 1e-6
    );
    Ok(())
}

#[test]
fn batas_ambil_tonase_dan_rit() -> TestResult {
    let p = blendrift::io::import("samples/limits.csv")?;
    let t = target();
    let b = optimize(&p, &t)?;
    assert_eq!(b.amounts, [500., 500.]);
    assert_eq!(maximum(&p, &t)?.amounts, [700., 600.]);
    assert_eq!(trips(&p, &t, &b.amounts, 30.)?.counts, [17, 16]);
    assert_eq!(integer_trips(&p, &t, 30., false)?.counts, [17, 16]);
    let max = Target { tonnes: 1300., ..t };
    assert_eq!(integer_trips(&p, &max, 30., true)?.counts, [23, 20]);
    assert!(optimize(&p, &Target { tonnes: 499., ..t }).is_err());
    assert!(matches!(optimize(&p, &Target{tonnes:1400.,..t}),Err(Error::Shortage(d)) if d==100.));
    assert!(restore_integer_trips(&p, &t, 30., false, vec![16, 17]).is_err());
    assert!(restore_integer_trips(&p, &t, 30., false, vec![24, 9]).is_err());
    Ok(())
}

#[test]
fn batas_ambil_terkunci_dan_stok_dikecualikan() -> TestResult {
    let mut p = data()?;
    let t = target();
    p[0].min_take_t = Some(500.);
    p[0].max_take_t = Some(500.);
    let b = optimize(&p, &t)?;
    assert_eq!(b.amounts, [500., 500.]);
    assert!(integer_trips(&p, &t, 30., false).is_err());
    assert!(trips(&p, &t, &b.amounts, 30.).is_err());
    p[1].max_take_t = Some(0.);
    assert_eq!(maximum(&p, &t)?.amounts, [500., 0.]);
    p[0].min_take_t = Some(0.);
    p[0].max_take_t = Some(0.);
    assert!(maximum(&p, &t).is_err());
    Ok(())
}

#[test]
fn dmt_tetap_dan_rit_terdekat() -> TestResult {
    let piles = data()?;
    let t = Target {
        minimize_cost: false,
        tolerance_pct: None,
        basis: Basis::Dry,
        tonnes: 850.,
        ..target()
    };
    let b = optimize(&piles, &t)?;
    assert_abs_diff_eq!(b.dry_t, 850., epsilon = 1e-6);
    assert_abs_diff_eq!(b.amounts[0], 425. / 0.9, epsilon = 1e-6);
    assert_abs_diff_eq!(b.amounts[1], 425. / 0.8, epsilon = 1e-6);
    let rounded = trips(&piles, &t, &b.amounts, 30.)?;
    assert_eq!(rounded.counts, [16, 17]);
    assert_eq!(rounded.delta_t, -10.);
    // 27a + 24b is divisible by three. 849 is feasible with 19 and 14 trips.
    let best = integer_trips(&piles, &t, 30., false)?;
    assert!(best.passed);
    assert_eq!(best.blend.dry_t, 849.);
    assert_eq!(best.delta_t, -1.);
    assert_eq!(
        best.blend.wet_t,
        best.counts.iter().sum::<u64>() as f64 * 30.
    );
    Ok(())
}

#[test]
fn dmt_maksimum_stok_dan_batas() -> TestResult {
    let piles = data()?;
    let t = Target {
        minimize_cost: false,
        tolerance_pct: None,
        basis: Basis::Dry,
        tonnes: 1800.,
        al_min: 48.,
        ..target()
    };
    assert!(matches!(optimize(&piles,&t),Err(Error::Shortage(d)) if d==100.));
    let b = maximum(&piles, &t)?;
    assert_abs_diff_eq!(b.dry_t, 1350., epsilon = 1e-6);
    assert_abs_diff_eq!(b.wet_t, 1562.5, epsilon = 1e-6);
    let t = Target {
        tonnes: b.dry_t,
        ..t
    };
    let best = integer_trips(&piles, &t, 30., true)?;
    assert_eq!(best.counts, [33, 18]);
    assert_eq!(best.blend.dry_t, 1323.);
    assert_eq!(best.delta_t, -27.);
    assert!(
        restore_integer_trips(
            &piles,
            &Target { tonnes: 1320., ..t },
            30.,
            true,
            vec![33, 18]
        )
        .is_err()
    );
    let limited = blendrift::io::import("samples/limits.csv")?;
    assert!(optimize(&limited, &Target { tonnes: 449., ..t }).is_err());
    assert_abs_diff_eq!(
        maximum(&limited, &Target { al_min: 47., ..t })?.dry_t,
        1110.,
        epsilon = 1e-6
    );
    Ok(())
}

#[test]
fn ambil_semua() -> TestResult {
    let r = blend(&data()?, &[1000., 1000.])?;
    displayed(r.quality.al, 47.18);
    displayed(r.quality.si, 5.41);
    displayed(r.quality.fe, 10.94);
    displayed(r.quality.water, 15.00);
    Ok(())
}

#[test]
fn optimasi() -> TestResult {
    let r = optimize(&data()?, &target())?;
    displayed(r.amounts[0], 470.59);
    displayed(r.amounts[1], 529.41);
    displayed(r.quality.al, 47.00);
    displayed(r.quality.si, 5.50);
    assert_abs_diff_eq!(r.wet_t, 1000., epsilon = 1e-6);
    assert_abs_diff_eq!(r.quality.al, 47., epsilon = 1e-6);
    Ok(())
}

#[test]
fn margin_al() -> TestResult {
    let mut t = target();
    t.margin.al = 0.5;
    let r = optimize(&data()?, &t)?;
    displayed(r.amounts[0], 554.46);
    displayed(r.amounts[1], 445.54);
    Ok(())
}

#[test]
fn al_mustahil() -> TestResult {
    let t = Target {
        al_min: 51.,
        ..target()
    };
    let Err(Error::Infeasible(gaps)) = optimize(&data()?, &t) else {
        panic!("Seharusnya gagal mutu")
    };
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].0, Parameter::Al);
    displayed(gaps[0].1, 1.00);
    Ok(())
}

#[test]
fn stok_kurang() -> TestResult {
    let t = Target {
        tonnes: 2500.,
        ..target()
    };
    assert!(matches!(optimize(&data()?, &t), Err(Error::Shortage(500.))));
    Ok(())
}

#[test]
fn stok_desimal_dan_toleransi() -> TestResult {
    let mut piles = data()?;
    piles[0].tonase_basah_t = 0.7;
    piles[1].tonase_basah_t = 0.1;
    for wet_t in [0.8, 0.8000005] {
        let t = Target {
            tonnes: wet_t,
            ..target()
        };
        let result = optimize(&piles, &t)?;
        assert_abs_diff_eq!(result.wet_t, wet_t, epsilon = 1e-6);
        assert!(result.amounts[0] <= 0.7 && result.amounts[1] <= 0.1);
    }
    let t = Target {
        tonnes: 0.800002,
        ..target()
    };
    let Err(Error::Shortage(missing)) = optimize(&piles, &t) else {
        panic!("Kekurangan di atas toleransi harus ditolak");
    };
    assert_abs_diff_eq!(missing, 0.000002, epsilon = 1e-12);
    let tiny = Target {
        tonnes: 0.0000005,
        ..target()
    };
    assert!(matches!(optimize(&[], &tiny), Err(Error::Shortage(_))));
    Ok(())
}

#[test]
fn target_melampaui_rentang_perhitungan_kadar() -> TestResult {
    let mut p = data()?;
    p[0].tonase_basah_t = 1e308;
    let t = Target {
        tonnes: 1e308,
        ..target()
    };
    assert!(matches!(optimize(&p, &t), Err(Error::Invalid(_))));
    Ok(())
}

#[test]
fn target_sangat_kecil_tetap_proporsional() -> TestResult {
    let mut p = data()?;
    let mut t = target();
    for wet in [1e-10, 1e-300] {
        t.tonnes = wet;
        p[0].tonase_basah_t = wet;
        let r = optimize(&p, &t)?;
        assert_abs_diff_eq!(r.wet_t / wet, 1., epsilon = 1e-6);
        assert_abs_diff_eq!(r.amounts[0] / wet, 8. / 17., epsilon = 1e-6);
    }
    Ok(())
}

#[test]
fn rit_30_t() -> TestResult {
    let p = data()?;
    let t = target();
    let r = optimize(&p, &t)?;
    let plan = trips(&p, &t, &r.amounts, 30.)?;
    assert_eq!(plan.counts, [16, 17]);
    assert_eq!(plan.blend.wet_t, 990.);
    assert_eq!(plan.delta_t, -10.);
    assert!(plan.passed);
    for capacity in [f64::NAN, f64::INFINITY, f64::MIN_POSITIVE, f64::MAX] {
        assert!(trips(&p, &t, &r.amounts, capacity).is_err());
    }
    Ok(())
}

#[test]
fn rit_gagal_mutu_dan_stok() -> TestResult {
    let mut p = data()?;
    let t = target();
    let r = optimize(&p, &t)?;
    let plan = trips(&p, &t, &r.amounts, 250.)?;
    assert!(plan.passed);
    p[0].tonase_basah_t = 480.;
    let plan = trips(&p, &t, &r.amounts, 250.)?;
    assert_eq!(plan.counts, [1, 3]);
    assert!(!plan.passed);
    p[1].tonase_basah_t = 550.;
    assert!(trips(&p, &t, &r.amounts, 250.).is_err());
    assert!(trips(&p, &t, &r.amounts, 0.).is_err());
    Ok(())
}

#[test]
fn setengah_rit_desimal_dibulatkan_ke_atas() -> TestResult {
    let mut p = data()?;
    p[0].tonase_basah_t = 1100.;
    let mut t = target();
    for (wet, expected) in [(1025.099, 33), (1025.1, 34), (1025.101, 34)] {
        t.tonnes = wet;
        let plan = trips(&p, &t, &[wet, 0.], 30.6)?;
        assert_eq!(plan.counts, [expected, 0]);
    }
    Ok(())
}

#[test]
fn rit_desimal() -> TestResult {
    let mut p = data()?;
    p[0].tonase_basah_t = 0.3;
    let t = Target {
        tonnes: 0.3,
        ..target()
    };
    let plan = trips(&p, &t, &[0.3, 0.], 0.1)?;
    assert_eq!(plan.counts, [3, 0]);
    assert_eq!(plan.blend.wet_t, 0.3);
    Ok(())
}

#[test]
fn validasi() -> TestResult {
    let mut p = data()?;
    assert!(blend(&p, &[0., 0.]).is_err());
    assert!(blend(&p, &[1001., 0.]).is_err());
    assert!(blend(&p, &[f64::NAN, 0.]).is_err());
    p[0].kadar_air_pct = 100.;
    assert!(validate(&p).is_err());
    p[0].kadar_air_pct = 0.;
    p[0].al2o3_pct = 90.;
    assert!(validate(&p).is_err());
    p[0].al2o3_pct = 50.;
    p[0].id = "B".into();
    assert!(validate(&p).is_err());
    Ok(())
}

#[test]
fn batas_opsional_dan_margin() -> TestResult {
    let p = data()?;
    let mut t = target();
    t.water_max = Some(13.);
    t.margin.water = 1.;
    let r = optimize(&p, &t)?;
    assert_abs_diff_eq!(r.quality.water, 12., epsilon = 1e-6);
    t.fe_max = Some(11.);
    t.margin.fe = 1.;
    assert_abs_diff_eq!(optimize(&p, &t)?.quality.fe, 10., epsilon = 1e-6);
    t.margin.si = 6.;
    assert!(matches!(optimize(&p,&t),Err(Error::Infeasible(gaps)) if gaps==[(Parameter::Si,4.)]));
    Ok(())
}

#[test]
fn lima_ratus_stockpile() -> TestResult {
    let mut p: Vec<_> = data()?.into_iter().cycle().take(500).collect();
    for (i, s) in p.iter_mut().enumerate() {
        s.id = i.to_string();
    }
    let start = Instant::now();
    let r = optimize(
        &p,
        &Target {
            tonnes: 250_000.,
            ..target()
        },
    )?;
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_abs_diff_eq!(r.quality.al, 47., epsilon = 1e-6);
    Ok(())
}

// Sumber dan batas penggunaan data ada di samples/sandai.md.
#[test]
fn sandai_mutu_setelah_pembulatan_rit() -> TestResult {
    let p = blendrift::io::import("samples/sandai.csv")?;
    for (margin, passed) in [(0., false), (0.05, true)] {
        let t = Target {
            minimize_cost: false,
            tolerance_pct: None,
            basis: Basis::Wet,
            tonnes: 2100.,
            al_min: 50.,
            si_max: 5.5,
            fe_max: None,
            water_max: Some(15.),
            margin: Quality {
                al: margin,
                si: margin,
                water: margin,
                fe: 0.,
            },
        };
        let r = optimize(&p, &t)?;
        let plan = trips(&p, &t, &r.amounts, 30.)?;
        assert_eq!(plan.blend.wet_t, 2100.);
        assert_eq!(plan.passed, passed);
        if !passed {
            assert!(plan.blend.quality.water > 15.);
            assert_eq!(format!("{:.2}", plan.blend.quality.water), "15.00");
        }
    }
    Ok(())
}
