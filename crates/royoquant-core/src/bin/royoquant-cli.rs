use chrono::NaiveDate;
use royoquant_core::{
    build_strategy, costs::fee_model_by_id, extend_with_missing_symbols, load_library,
    missing_symbols, run_backtest, BacktestConfig, DataProvenance, HttpYahooSource, MarketDataset,
    DEFAULT_FETCH_RANGE,
};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    std::env::var("ROYOQUANT_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

fn load_dataset(root: &PathBuf) -> MarketDataset {
    let state_path = root.join("data").join("royoquant_state.json");
    if let Ok(raw) = std::fs::read_to_string(&state_path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(ds_val) = v.get("dataset") {
                if let Ok(ds) = serde_json::from_value::<MarketDataset>(ds_val.clone()) {
                    return ds;
                }
            }
        }
    }
    // Deterministic offline synthetic fallback for zero-friction student CLI experiments
    let symbols = vec![
        "SPY".to_string(),
        "EFA".to_string(),
        "IEF".to_string(),
        "VNQ".to_string(),
        "DBC".to_string(),
        "GLD".to_string(),
    ];
    let mut dates = Vec::new();
    let mut prices = Vec::new();
    let mut usd_clp = Vec::new();
    let mut d = NaiveDate::from_ymd_opt(2024, 1, 2).unwrap();
    let mut cur = vec![100.0; symbols.len()];
    for i in 0..504 {
        dates.push(d);
        for (j, p) in cur.iter_mut().enumerate() {
            let drift = match j {
                0 => 0.0004,
                2 => 0.00015,
                _ => 0.00025,
            };
            let r = drift + ((i * (j + 2)) as f64 * 0.29).sin() * 0.009;
            *p = (*p * (1.0 + r)).max(1.0);
        }
        prices.push(cur.clone());
        usd_clp.push(950.0 + (i as f64) * 0.08);
        d = d.succ_opt().unwrap();
    }
    MarketDataset {
        dates,
        symbols,
        prices,
        usd_clp,
        benchmark_symbol: "SPY".to_string(),
        benchmark_is_sp500: true,
        provenance: DataProvenance::SyntheticReference,
        provenance_note: "synthetic-offline-cli (no data/royoquant_state.json found)".to_string(),
        updated_at: chrono::Utc::now(),
    }
}

fn print_usage() {
    println!("RoyoQuant CLI — Laboratorio cuantitativo abierto (MIT)");
    println!("Uso:");
    println!(
        "  royoquant-cli library list                 Lista todas las fichas de la biblioteca"
    );
    println!("  royoquant-cli library validate             Valida esquema, linaje y anti-autocertificación");
    println!("  royoquant-cli library show <id>            Muestra el detalle de una ficha");
    println!("  royoquant-cli library eval <id> [--lag N] [--fetch-missing [--fetch-range R]]");
    println!("                                             Evalúa una estrategia ejecutable (default lag=1)");
    println!("      --fetch-missing                        Descarga de Yahoo el universo íntegro que falte");
    println!("                                             íntegro o error; rechaza base sintética; no persiste)");
    println!("      --fetch-range R                        Rango Yahoo a descargar (default {DEFAULT_FETCH_RANGE})");
}

/// Opciones de `library eval`, separadas para poder probarlas sin red ni ficheros.
#[derive(Debug, Clone, PartialEq, Eq)]
struct EvalOpts {
    lag: usize,
    fetch_missing: bool,
    fetch_range: String,
}

fn parse_eval_opts(args: &[String]) -> EvalOpts {
    let lag: usize = args
        .windows(2)
        .find(|w| w[0] == "--lag")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(1);
    let fetch_range = args
        .windows(2)
        .find(|w| w[0] == "--fetch-range")
        .map(|w| w[1].clone())
        .filter(|r| !r.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FETCH_RANGE.to_string());
    EvalOpts {
        lag,
        fetch_missing: args.iter().any(|a| a == "--fetch-missing"),
        fetch_range,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_usage();
        return;
    }
    let root = repo_root();
    let lab_dir = root.join("data");

    match args[1].as_str() {
        "library" => {
            let sub = args.get(2).map(|s| s.as_str()).unwrap_or("list");
            let lib = load_library(&root, Some(&lab_dir));
            match sub {
                "list" => {
                    println!(
                        "Biblioteca RoyoQuant: {} fichas ({} ejecutables en Rust)",
                        lib.report.total_cards, lib.report.runnable_in_rust
                    );
                    println!(
                        "{:<34} {:<21} {:<20} {:<10} {}",
                        "ID", "CATEGORÍA", "CLASIFICACIÓN", "RUST", "NOMBRE"
                    );
                    println!("{}", "-".repeat(120));
                    for c in &lib.cards {
                        let rust = c.implementation.rust_strategy_id.as_deref().unwrap_or("—");
                        println!(
                            "{:<34} {:<21} {:<20} {:<10} {}",
                            c.id, c.category, c.classification, rust, c.name
                        );
                    }
                }
                "validate" => {
                    println!("Validación de biblioteca:");
                    println!("  Total fichas     : {}", lib.report.total_cards);
                    println!("  Ejecutables Rust : {}", lib.report.runnable_in_rust);
                    println!("  Categorías       : {:?}", lib.report.by_category);
                    println!("  Clasificaciones  : {:?}", lib.report.by_classification);
                    println!("  Estado científico: {:?}", lib.report.by_scientific_status);
                    if lib.report.valid {
                        println!("RESULTADO: VALID (0 errores, 0 autocertificaciones)");
                    } else {
                        println!("RESULTADO: INVALID ({} problemas)", lib.report.issues.len());
                        for issue in &lib.report.issues {
                            println!("  - [{}] {}", issue.file, issue.message);
                        }
                        std::process::exit(1);
                    }
                }
                "show" => {
                    let Some(id) = args.get(3) else {
                        eprintln!("Falta <id>. Uso: royoquant-cli library show <id>");
                        std::process::exit(2);
                    };
                    if let Some(c) = lib.cards.iter().find(|c| &c.id == id) {
                        println!("{}", serde_json::to_string_pretty(c).unwrap());
                    } else {
                        eprintln!("Ficha '{id}' no encontrada.");
                        std::process::exit(1);
                    }
                }
                "eval" => {
                    let Some(id) = args.get(3) else {
                        eprintln!("Falta <id>. Uso: royoquant-cli library eval <id> [--lag 1]");
                        std::process::exit(2);
                    };
                    let opts = parse_eval_opts(&args[4..]);
                    let lag = opts.lag;
                    let Some(c) = lib.cards.iter().find(|c| &c.id == id) else {
                        eprintln!("Ficha '{id}' no encontrada.");
                        std::process::exit(1);
                    };
                    let Some(rust_id) = c.implementation.rust_strategy_id.as_deref() else {
                        eprintln!("La ficha '{id}' es conceptual y no tiene implementación Rust ejecutable.");
                        std::process::exit(1);
                    };
                    let strat =
                        build_strategy(rust_id, &c.implementation.params).unwrap_or_else(|e| {
                            eprintln!("Error al instanciar '{rust_id}': {e}");
                            std::process::exit(1);
                        });
                    let mut ds = load_dataset(&root);
                    if opts.fetch_missing {
                        let source = match HttpYahooSource::new(opts.fetch_range.clone()) {
                            Ok(s) => s,
                            Err(e) => {
                                eprintln!("ERROR: {e}");
                                std::process::exit(1);
                            }
                        };
                        let required = c.implementation.universe.clone();
                        let pending = missing_symbols(&ds, &required);
                        if pending.is_empty() {
                            println!(
                                "  Fetch           : nada que descargar (universo ya presente)"
                            );
                        }
                        match extend_with_missing_symbols(&ds, &required, &source) {
                            Ok(ext) => {
                                if !ext.report.fetched_symbols.is_empty() {
                                    println!(
                                        "  Fetch OK        : descargados {} de Yahoo (range={}) | ventana común {}..{} ({} de {} días base, {} barras nulas descartadas)",
                                        ext.report.fetched_symbols.join(","),
                                        opts.fetch_range,
                                        ext.report.window_start,
                                        ext.report.window_end,
                                        ext.report.common_days,
                                        ext.report.base_days,
                                        ext.report.skipped_bars
                                    );
                                    println!("  Persistencia    : ninguna (dataset extendido sólo en memoria)");
                                }
                                ds = ext.dataset;
                            }
                            Err(e) => {
                                eprintln!(
                                    "ERROR: --fetch-missing no pudo completar el universo, no se evalúa a medias: {e}"
                                );
                                std::process::exit(1);
                            }
                        }
                    }
                    let missing: Vec<String> = c
                        .implementation
                        .universe
                        .iter()
                        .filter(|sym| !ds.symbols.iter().any(|s| s.eq_ignore_ascii_case(sym)))
                        .cloned()
                        .collect();
                    if !missing.is_empty() {
                        if opts.fetch_missing {
                            eprintln!(
                                "ERROR: tras la descarga siguen faltando símbolos: {}",
                                missing.join(", ")
                            );
                            std::process::exit(1);
                        }
                        println!(
                            "  AVISO           : Símbolos del universo ausentes en este dataset local: {} (se evalúa solo con símbolos disponibles; usa --fetch-missing para descargarlos).",
                            missing.join(", ")
                        );
                    }
                    let cfg = BacktestConfig {
                        initial_capital_usd: 10_000.0,
                        initial_weights: vec![],
                        fee_model_id: "xtb_chile".to_string(),
                        is_fx_conversion: true,
                        oos_fraction: 0.30,
                        execution_lag: lag,
                    };
                    let fm = fee_model_by_id(&cfg.fee_model_id);
                    let res = run_backtest(&ds, strat.as_ref(), fm.as_ref(), &cfg, 1, 0.0, 0.0);
                    println!("Evaluación honesta (execution_lag={lag}, fee=xtb_chile)");
                    println!("  Ficha           : {} ({})", c.name, c.id);
                    println!("  Motor Rust      : {}", rust_id);
                    println!(
                        "  Dataset         : {} ({} días, {})",
                        ds.symbols.join(","),
                        ds.dates.len(),
                        ds.provenance_note
                    );
                    println!(
                        "  Retorno total   : {:+.2}% USD / {:+.2}% CLP",
                        res.metrics.total_return * 100.0,
                        res.metrics.total_return_clp * 100.0
                    );
                    println!(
                        "  Exceso vs {}   : {:+.2}%",
                        ds.benchmark_symbol,
                        res.metrics.excess_return_vs_bench * 100.0
                    );
                    println!(
                        "  Sharpe IS / OOS : {:.2} / {:.2}",
                        res.is_sharpe, res.oos_sharpe
                    );
                    println!(
                        "  Max Drawdown    : {:.2}%",
                        res.metrics.max_drawdown * 100.0
                    );
                    println!("  Comisiones USD  : ${:.2}", res.metrics.total_fees_usd);
                    println!(
                        "  Veredicto       : {:?} — {}",
                        res.verdict, res.verdict_reason
                    );
                }
                _ => print_usage(),
            }
        }
        _ => print_usage(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn eval_opts_default_to_lag_1_without_fetch() {
        let opts = parse_eval_opts(&args(&[]));
        assert_eq!(opts.lag, 1);
        assert!(!opts.fetch_missing);
        assert_eq!(opts.fetch_range, DEFAULT_FETCH_RANGE);
    }

    #[test]
    fn eval_opts_read_flag_lag_and_range_in_any_order() {
        let opts = parse_eval_opts(&args(&[
            "--fetch-range",
            "2y",
            "--lag",
            "3",
            "--fetch-missing",
        ]));
        assert_eq!(opts.lag, 3);
        assert!(opts.fetch_missing);
        assert_eq!(opts.fetch_range, "2y");
    }

    #[test]
    fn eval_opts_ignore_empty_range_and_keep_default() {
        let opts = parse_eval_opts(&args(&["--fetch-range", "  ", "--fetch-missing"]));
        assert_eq!(opts.fetch_range, DEFAULT_FETCH_RANGE);
        assert!(opts.fetch_missing);
    }
}
