//! The SAFETY CHECKS page (key `k`): rippled's 32 invariant checks, the rules rippled tests after every transaction
//! before it accepts the result, run by our validator over every transaction its Rust engine writes. Watch mode: a
//! failed check changes nothing, it is counted here and written as a receipt. Reads /api/engine "invariants".

use super::*;

fn kv(k: &str, mut v: Vec<Span<'static>>) -> Line<'static> {
    let mut l = vec![Span::styled(format!(" {k:<11}"), Style::new().fg(pal().violet).add_modifier(Modifier::BOLD))];
    l.append(&mut v);
    Line::from(l)
}

/// One check's row: its light, its name, what it guards, and its failures.
fn row(c: &Value, width: usize) -> Line<'static> {
    let p = pal();
    let name = c["name"].as_str().unwrap_or("?").to_string();
    let about = c["about"].as_str().unwrap_or("").to_string();
    let failed = c["failed"].as_u64().unwrap_or(0);
    let crashed = c["crashed"].as_u64().unwrap_or(0);
    let ported = c["ported"].as_bool().unwrap_or(false);
    let (light, color) = if !ported {
        ("○", p.dim)
    } else if failed > 0 {
        ("●", p.bad)
    } else if crashed > 0 {
        ("●", p.warn)
    } else {
        ("●", p.good)
    };
    let count = if !ported {
        dim("not built")
    } else if failed > 0 {
        bold(format!("{} failed", commas(failed)), p.bad)
    } else if crashed > 0 {
        bold(format!("{} crashed", commas(crashed)), p.warn)
    } else {
        bold("0", p.good)
    };
    let nw = 36usize;
    let aw = width.saturating_sub(nw + 16);
    let about: String = about.chars().take(aw).collect();
    Line::from(vec![
        sp(format!(" {light} "), color),
        Span::styled(format!("{name:<nw$}"), Style::new().fg(p.ink).add_modifier(Modifier::BOLD)),
        dim(format!("{about:<aw$} ")),
        count,
    ])
}

pub fn draw(f: &mut Frame, g: &Shared, paused: bool) {
    let p = pal();
    let area = f.area();
    f.render_widget(Block::new().style(Style::new().bg(p.bg)), area);
    let sn = &g.snap;
    let inv = &sn.eng["invariants"];
    let rows = Layout::vertical([Constraint::Length(1), Constraint::Length(9), Constraint::Fill(1), Constraint::Length(1)]).split(area);
    draw_header(f, rows[0], sn);

    if inv.is_null() {
        let lines = vec![
            Line::from(""),
            kv("not yet", vec![ink("this validator build doesn't run the safety checks; they arrive with the next deploy")]),
            Line::from(""),
            kv("what", vec![dim("rippled's 32 rules, tested after every transaction before its result is accepted")]),
        ];
        f.render_widget(Paragraph::new(lines).block(panel(vec![bold("SAFETY CHECKS", p.ink)], p.violet)), rows[1].union(rows[2]));
        draw_footer(f, rows[3], sn, paused);
        return;
    }

    let failed = u(inv, &["failed"]);
    let crashed = u(inv, &["crashed"]);
    let ported = u(inv, &["ported"]);
    let total = u(inv, &["total"]).max(32);
    let status = if failed > 0 {
        bold(format!("✗ {} FAILED", commas(failed)), p.bad)
    } else if crashed > 0 {
        bold(format!("! {} crashed", commas(crashed)), p.warn)
    } else {
        bold(format!("✓ all {ported} holding"), p.good)
    };
    let mut lines = vec![
        kv("status", vec![status, dim(format!(" · {ported} of rippled's {total} checks running · watch mode"))]),
        kv("checked", vec![
            ink(commas(u(inv, &["txs_checked"]))),
            dim(format!(" transactions over {} ledgers since the validator started", commas(u(inv, &["ledgers"])))),
        ]),
        kv("what", vec![dim("after every transaction our Rust engine writes, the same 32 rules rippled tests before it accepts one")]),
        kv("watch", vec![dim("a failure changes nothing: it is counted below and saved as a receipt (invariants.jsonl)")]),
        kv("look for", vec![
            sp("● ", p.good), dim("green 0 = never failed, all is well  "),
            sp("● ", p.bad), dim("red = our engine left a state rippled would refuse: drill it  "),
            sp("○ ", p.dim), dim("grey = not built yet"),
        ]),
    ];
    let last = &inv["last"];
    if !last.is_null() {
        lines.push(kv("last", vec![
            bold(format!("#{} ", commas(u(last, &["seq"]))), p.bad),
            ink(format!("{} {} ", s(last, &["type"]), s(last, &["tx"]).chars().take(12).collect::<String>())),
            bold(format!("{}: ", s(last, &["check"])), p.bad),
            dim(s(last, &["why"]).chars().take(90).collect::<String>()),
        ]));
    }
    f.render_widget(Paragraph::new(lines).block(panel(vec![bold("SAFETY CHECKS", p.ink), dim(" · rippled's invariants, run on our engine")], p.violet)), rows[1]);

    let checks: Vec<Value> = inv["checks"].as_array().cloned().unwrap_or_default();
    let half = checks.len().div_ceil(2);
    let parts = Layout::vertical([Constraint::Length(half as u16 + 2), Constraint::Fill(1)]).split(rows[2]);
    let cols = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(parts[0]);
    for (i, col) in cols.iter().enumerate() {
        let w = col.width.saturating_sub(2) as usize;
        let part: Vec<Line> = checks.iter().skip(i * half).take(half).map(|c| row(c, w)).collect();
        let title = if i == 0 { format!("THE 32 RULES · 1-{half}") } else { format!("{}-{}", half + 1, checks.len()) };
        f.render_widget(Paragraph::new(part).block(panel(vec![bold(title, p.ink), dim(" · failures since start")], p.violet)), *col);
    }
    // What the rules protect, in groups, for a reader who doesn't know the names.
    let guide = [
        ("XRP itself", "no XRP is ever created; it only shrinks by the fees burned; no balance goes negative"),
        ("accounts", "accounts appear and disappear only through the right transactions, and leave nothing behind"),
        ("fields", "an object never changes type, and the fields that must never change, don't"),
        ("tokens", "frozen tokens don't move; trust lines are never for XRP; clawback takes from one holder"),
        ("the DEX", "offers and order-book pages are well formed; permissioned offers stay in their domain"),
        ("AMM pools", "a pool never loses value against the LP tokens it has issued"),
        ("NFTs", "NFT pages stay linked and sorted; minted and burned counts move only as they should"),
        ("MPTs", "multi-purpose tokens are issued, held and moved within their issuance's rules"),
        ("vaults, loans", "vault assets and shares stay in step; loans and brokers keep valid balances"),
    ];
    let glines: Vec<Line> = guide
        .iter()
        .map(|(k, v)| Line::from(vec![Span::styled(format!(" {k:<14}"), Style::new().fg(p.violet).add_modifier(Modifier::BOLD)), dim(v.to_string())]))
        .collect();
    f.render_widget(Paragraph::new(glines).block(panel(vec![bold("WHAT THE RULES PROTECT", p.ink), dim(" · in plain words")], p.violet)), parts[1]);
    draw_footer(f, rows[3], sn, paused);
}
