//! `bin/tui --explain SEAT`: one agent's reasoning, turn by turn, beside the
//! board it is reasoning about.
//!
//! Everything on it is read from the search that chose the move
//! ([`crate::record::Agent::explain_play`]) or computed from positions that
//! search reached. Nothing here searches again, so the reasons shown cannot
//! belong to a different move than the one played.
//!
//! The figures do not all have the same standing, and the legend says which is
//! which:
//!
//! * **share** — of the simulations that completed a turn, the percentage that
//!   played this one. The search's own verdict; MCTS plays the most-visited.
//! * **~pts** — the backed-up value read back from `z_rel` as points ahead of
//!   the table average. Approximate (a mean of `tanh` is not the `tanh` of a
//!   mean) but monotone, so the ordering is exact.
//! * **P(win)** and **final** — the network's trained `rank` and `score` heads
//!   at the position the turn leads to: a second opinion from the same net, not
//!   the number the search backed up. A heuristic agent has no P(win), and its
//!   `final` is `eval::heuristic`'s estimate.
//! * **gains** — `eval::components` for the mover, differenced between the two
//!   positions. The heuristic's own attribution: exact for points banked and
//!   for liquidation, an estimate for the rest. Under `@BLEND` it is that share
//!   of the agent's leaf value. It is *not* the network's attribution — the net
//!   has none: its `decomp` head is never supervised, so it is not read.
//! * **expects next** — the most-visited path past the commit edge, one line
//!   per complete turn, until the tree thins out.

use std::time::Duration;

use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

use crate::eval::{components, heuristic};
use crate::ids::*;
// Named, so it wins over `ratatui::prelude::Color`'s glob — as in `ui.rs`.
use crate::ids::Color;
use crate::moves::Move;
use crate::record::{ExplainedLine, Reply, TurnExplanation, Z_SCALE};
use crate::state::GameState;
use crate::ui::{self, boxed, dim, label, App, BottomPane, Decision, SidePane};

/// One explained turn.
pub struct Explained {
    pub who: PlayerId,
    /// The day it was played on.
    pub day: u8,
    /// The position it was played from.
    pub before: GameState,
    pub played: Option<Move>,
    pub took: Duration,
    /// `None` from an agent with no search to read.
    pub why: Option<TurnExplanation>,
    /// The chain of sub-decisions that actually played it.
    pub decisions: Vec<Decision>,
}

/// The `--explain` view: which seat it follows, and what it last saw.
pub struct ExplainView {
    pub seat: PlayerId,
    pub agent: String,
    pub last: Option<Explained>,
    /// Turns explained so far.
    pub turns: u32,
}

impl ExplainView {
    pub fn new(seat: PlayerId, agent: String) -> Self {
        ExplainView {
            seat,
            agent,
            last: None,
            turns: 0,
        }
    }
}

// ---- small pieces --------------------------------------------------------

/// `eval::components`' terms under names a reader can place, in
/// `Components::NAMES` order.
const TERMS: [&str; 8] = [
    "banked", "cash-out", "held", "temples", "research", "board", "monuments", "food",
];

fn name(c: Color) -> &'static str {
    match c {
        Color::Red => "Red",
        Color::Green => "Green",
        Color::Blue => "Blue",
        Color::Yellow => "Yellow",
    }
}

fn seat_style(g: &GameState, p: PlayerId) -> Style {
    Style::default().fg(ui::colour(g.players[p.idx()].color))
}

/// A backed-up value read back as points ahead of the table average. The same
/// inversion as [`Decision::points`], and approximate for the same reason.
fn pts(value: f32) -> f32 {
    value.clamp(-0.999, 0.999).atanh() * Z_SCALE
}

/// At most `w` columns, with an ellipsis if anything was cut.
fn fit(s: &str, w: usize) -> String {
    if s.chars().count() <= w {
        return s.to_string();
    }
    if w == 0 {
        return String::new();
    }
    let mut out: String = s.chars().take(w - 1).collect();
    out.push('…');
    out
}

/// Greedy word wrap. A move's text is one long line of tokens, and the
/// sentence it forms is the one thing on the panel worth reading whole.
fn wrap(s: &str, w: usize) -> Vec<String> {
    let w = w.max(8);
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split(' ') {
        let fits = line.chars().count() + 1 + word.chars().count() <= w;
        if !line.is_empty() && !fits {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// A reply's move in words, or its steps where they do not make a `Move`.
fn reply_text(r: &Reply) -> String {
    match &r.mv {
        Some(m) => ui::row_text(m),
        None => r.steps.iter().map(ui::step_label).collect::<Vec<_>>().join(" › "),
    }
}

/// The best opponent's heuristic estimate — the other half of `eval::margin`.
fn best_rival(g: &GameState, p: PlayerId) -> f32 {
    PlayerId::ALL
        .iter()
        .filter(|&&q| q != p)
        .map(|&q| heuristic(g, q))
        .fold(f32::NEG_INFINITY, f32::max)
}

/// Where the played move sits in its own search's list, and the best line
/// that is not it — the alternative the explanation has to answer.
fn played_and_rival<'a>(
    why: &'a TurnExplanation,
    played: Option<&Move>,
) -> (Option<(usize, &'a ExplainedLine)>, Option<&'a ExplainedLine>) {
    let at = played.and_then(|m| why.lines.iter().position(|l| l.mv.same_effect(m)));
    let rival = why
        .lines
        .iter()
        .enumerate()
        .find(|(i, _)| Some(*i) != at)
        .map(|(_, l)| l);
    (at.map(|i| (i, &why.lines[i])), rival)
}

// ---- the right column ----------------------------------------------------

impl SidePane for ExplainView {
    /// What each column means, shortest and surest first, so a narrow
    /// terminal cuts the glosses rather than the definitions.
    fn legend(&self, f: &mut Frame, area: Rect, _app: &App) -> bool {
        let text = " share = % of the sims that finished a turn and played this one · \
                    ~pts = backed-up value, pts ahead of the table · \
                    P(win), final = the net's heads there (heuristic: its estimate) · \
                    gains = heuristic terms right after the turn, before any reply";
        f.render_widget(
            Paragraph::new(Line::styled(fit(text, area.width as usize), dim())),
            area,
        );
        true
    }

    fn side(&self, f: &mut Frame, area: Rect, app: &App) {
        let g = &app.game.state;
        let c = g.players[self.seat.idx()].color;
        let block = boxed_owned(format!(
            "Explain · {} · {}",
            name(c),
            ui::short_agent(&self.agent)
        ));
        let inner = block.inner(area);
        f.render_widget(block, area);
        if inner.width < 10 || inner.height < 3 {
            return;
        }
        let lines = match &self.last {
            None => waiting(self, app),
            Some(x) => account(x, inner.width as usize, inner.height as usize),
        };
        f.render_widget(Paragraph::new(lines), inner);
    }
}

/// `ui::boxed`, for a title built per frame: that one borrows its title, and
/// adding a second title to it draws both.
fn boxed_owned(title: String) -> ratatui::widgets::Block<'static> {
    ratatui::widgets::Block::default()
        .borders(ratatui::widgets::Borders::ALL)
        .border_style(dim())
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(ratatui::style::Color::White),
        ))
}

/// A search's wall time: milliseconds below a second, where most heuristic
/// searches land and `0.0s` says nothing.
fn clock(d: Duration) -> String {
    if d < Duration::from_secs(1) {
        format!("{} ms", d.as_millis())
    } else {
        format!("{:.1}s", d.as_secs_f64())
    }
}

/// Before the followed seat has moved at all.
fn waiting(v: &ExplainView, app: &App) -> Vec<Line<'static>> {
    let g = &app.game.state;
    let c = name(g.players[v.seat.idx()].color);
    let mut gap = 0;
    let mut p = g.current;
    while p != v.seat && gap < N_PLAYERS {
        p = p.next(1);
        gap += 1;
    }
    let when = match gap {
        0 => format!("{c} is to move — its turn is being searched."),
        1 => format!("{c} moves after one more turn."),
        n => format!("{c} moves after {n} more turns."),
    };
    vec![
        Line::styled(when, label()),
        Line::raw(""),
        Line::styled(
            "Each of its turns is explained from the search that chose it:",
            dim(),
        ),
        Line::styled("what it weighed, why it preferred what it played,", dim()),
        Line::styled("and the replies it expects.", dim()),
    ]
}

/// The whole account of one turn, fitted to `w` columns and `h` rows.
fn account(x: &Explained, w: usize, h: usize) -> Vec<Line<'static>> {
    let g = &x.before;
    let p = x.who;
    let ps = seat_style(g, p).add_modifier(Modifier::BOLD);
    let who = name(g.players[p.idx()].color);
    let mut out: Vec<Line<'static>> = Vec::new();

    out.push(Line::from(vec![
        Span::styled(format!("Day {} · ", x.day), label()),
        Span::styled(format!("{who} played"), ps),
    ]));
    match &x.played {
        Some(m) => {
            for l in wrap(&ui::row_text(m), w.saturating_sub(2)).into_iter().take(3) {
                out.push(Line::raw(format!("  {l}")));
            }
        }
        None => out.push(Line::styled("  nothing — no legal move, so it passed", dim())),
    }

    let Some(why) = &x.why else {
        out.push(Line::raw(""));
        out.push(Line::styled(
            "This agent has no search to read, so there is nothing to explain",
            dim(),
        ));
        out.push(Line::styled("beyond the move itself.", dim()));
        return out;
    };

    let mut size = format!(
        "{} sims · {} · {} distinct turns completed",
        crate::record::thousands(why.sims as u64),
        clock(x.took),
        why.lines.len()
    );
    if !why.all_edges_open {
        size.push_str(" · some edges never opened");
    }
    out.push(Line::styled(fit(&size, w), dim()));
    out.push(Line::raw(""));

    let (played, rival) = played_and_rival(why, x.played.as_ref());

    // ---- weighed
    let place = why.lines.iter().take(8).any(|l| l.outlook.and_then(|o| o.place).is_some());
    let final_ = why.lines.iter().take(8).any(|l| l.outlook.is_some());
    let mut cols = String::from("  share   ~pts");
    if place {
        cols.push_str(" P(win)");
    }
    if final_ {
        cols.push_str("  final");
    }
    let cw = cols.chars().count();
    let text_w = w.saturating_sub(cw + 5);
    // Four columns of marker and rank, then the text column, as the rows lay out.
    out.push(Line::from(vec![
        Span::styled(format!("{:<width$}", "WEIGHED", width = text_w + 4), label()),
        Span::styled(cols, dim()),
    ]));

    // Twelve fixed rows below the table at most; the table takes the rest.
    let room = h.saturating_sub(out.len() + 12).clamp(3, 8);
    let mut shown: Vec<usize> = (0..why.lines.len().min(room)).collect();
    if let Some((i, _)) = played {
        if !shown.contains(&i) {
            shown.pop();
            shown.push(i);
        }
    }
    for &i in &shown {
        let l = &why.lines[i];
        let is_played = played.map(|(j, _)| j) == Some(i);
        let mark = if is_played { "▶" } else { " " };
        let mut cells = format!("{:>6.1}%  {:>+5.1}", l.share, pts(l.value));
        if place {
            match l.outlook.and_then(|o| o.place) {
                Some(pl) => cells.push_str(&format!("  {:>4.0}%", 100.0 * pl[p.idx()][0])),
                None => cells.push_str("      —"),
            }
        }
        if final_ {
            match l.outlook {
                Some(o) => cells.push_str(&format!("  {:>5.0}", o.score[p.idx()])),
                None => cells.push_str("      —"),
            }
        }
        let text = fit(&ui::row_text(&l.mv), text_w);
        let style = if is_played { ps } else { Style::default() };
        out.push(Line::from(vec![
            Span::styled(format!("{mark}{:>2} ", i + 1), style),
            Span::styled(format!("{text:<text_w$}"), style),
            Span::styled(cells, if is_played { style } else { dim() }),
        ]));
    }
    if played.is_none() && x.played.is_some() {
        out.push(Line::styled(
            "  (the move played is not among the turns its first search completed)",
            dim(),
        ));
    }
    out.push(Line::raw(""));

    // ---- why
    match (played, rival) {
        (Some((i, a)), Some(b)) => {
            let head = if i == 0 {
                "WHY THIS OVER #2"
            } else {
                "WHY THIS OVER #1 — later sub-decision searches changed course"
            };
            out.push(Line::styled(fit(head, w), label()));
            out.push(why_line(
                "search",
                format!(
                    "{:.0}% vs {:.0}% of the sims · ~{:+.1} pts for {who}",
                    a.share,
                    b.share,
                    pts(a.value) - pts(b.value)
                ),
                w,
            ));
            if let (Some(oa), Some(ob)) = (a.outlook, b.outlook) {
                let s = match (oa.place, ob.place) {
                    (Some(pa), Some(pb)) => format!(
                        "P(win) {:.0}% vs {:.0}% · final ~{:.0} vs ~{:.0}",
                        100.0 * pa[p.idx()][0],
                        100.0 * pb[p.idx()][0],
                        oa.score[p.idx()],
                        ob.score[p.idx()]
                    ),
                    _ => format!(
                        "final ~{:.0} vs ~{:.0} (heuristic estimate)",
                        oa.score[p.idx()],
                        ob.score[p.idx()]
                    ),
                };
                let tag = if oa.place.is_some() { "net" } else { "estimate" };
                out.push(why_line(tag, s, w));
            }
            if let (Some(sa), Some(sb)) = (a.leads_to, b.leads_to) {
                let (ta, tb) = (components(&sa, p).terms(), components(&sb, p).terms());
                let mut d: Vec<(usize, f32)> =
                    (0..TERMS.len()).map(|k| (k, ta[k] - tb[k])).collect();
                d.retain(|(_, v)| v.abs() >= 0.05);
                d.sort_by(|x, y| y.1.abs().total_cmp(&x.1.abs()));
                let gains = if d.is_empty() {
                    "no difference the heuristic can attribute".to_string()
                } else {
                    d.iter()
                        .take(4)
                        .map(|(k, v)| format!("{} {v:+.1}", TERMS[*k]))
                        .collect::<Vec<_>>()
                        .join(" · ")
                };
                out.push(why_line("gains", gains, w));
                let r = best_rival(&sa, p) - best_rival(&sb, p);
                let rivals = if r.abs() < 0.05 {
                    "the best rival's estimate is unchanged".to_string()
                } else if r < 0.0 {
                    format!("the best rival ends {:.1} pts lower", -r)
                } else {
                    format!("the best rival ends {r:.1} pts higher")
                };
                out.push(why_line("rivals", rivals, w));

                // `gains` and `rivals` are the static picture at the end of the
                // turn; `~pts` is backed up from the replies beyond it. When the
                // two point opposite ways that is the explanation, not a
                // contradiction: the move is chosen for what follows it.
                let static_edge: f32 = (0..TERMS.len()).map(|k| ta[k] - tb[k]).sum::<f32>() - r;
                let search_edge = pts(a.value) - pts(b.value);
                if search_edge >= 0.3 && static_edge <= -0.3 {
                    out.extend(why_wrapped(
                        "so",
                        "chosen for what follows: the search rates it higher, though \
                         the position right after the turn looks worse",
                        w,
                    ));
                }
            }
        }
        (Some(_), None) => {
            out.push(Line::styled("WHY", label()));
            out.push(Line::styled(
                "  it is the only turn the search completed",
                dim(),
            ));
        }
        _ => {}
    }

    // ---- the least certain link in the chain
    let least = x
        .decisions
        .iter()
        .filter_map(|d| d.runner_up.as_ref().map(|(r, s)| (d, r, d.share - s, *s)))
        .min_by(|a, b| a.2.total_cmp(&b.2));
    if let Some((d, r, _, rs)) = least {
        out.push(Line::raw(""));
        out.push(why_line(
            "closest",
            format!(
                "{} {:.0}% vs {} {:.0}% of {} options",
                d.chosen,
                100.0 * d.share,
                r,
                100.0 * rs,
                d.edges
            ),
            w,
        ));
    }
    out
}

fn why_line(tag: &str, text: String, w: usize) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {tag:<9}"), dim()),
        Span::raw(fit(&text, w.saturating_sub(11))),
    ])
}

/// [`why_line`] for a sentence, wrapped under its tag rather than cut off.
fn why_wrapped(tag: &str, text: &str, w: usize) -> Vec<Line<'static>> {
    wrap(text, w.saturating_sub(11))
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            Line::from(vec![
                Span::styled(format!("  {:<9}", if i == 0 { tag } else { "" }), dim()),
                Span::raw(l),
            ])
        })
        .collect()
}

// ---- the bottom strip and the last row -----------------------------------

impl BottomPane for ExplainView {
    /// Handed back mid-search, when the viewer's own Thinking display is the
    /// thing worth showing.
    fn takes_pane(&self, app: &App) -> bool {
        app.thinking.is_none()
    }

    fn pane(&self, f: &mut Frame, area: Rect, app: &App) {
        let Some(x) = &self.last else {
            f.render_widget(
                Paragraph::new(Line::styled(
                    "  nothing explained yet",
                    dim(),
                ))
                .block(boxed("Explain")),
                area,
            );
            return;
        };
        let (l, r) = if area.width >= 100 {
            let c = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(area);
            (c[0], c[1])
        } else {
            let c = Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(area);
            (c[0], c[1])
        };
        let _ = app;
        did(f, l, x);
        expects(f, r, x);
    }

    fn line(&self, f: &mut Frame, area: Rect, app: &App) {
        let c = name(app.game.state.players[self.seat.idx()].color);
        let play = if app.autoplay { "a pause" } else { "a resume" };
        let turns = match self.turns {
            1 => "1 turn".to_string(),
            n => format!("{n} turns"),
        };
        let text = format!(
            " explaining {c} · {turns} explained · {play} · n step · q quit   {}",
            app.status
        );
        f.render_widget(
            Paragraph::new(Line::styled(fit(&text, area.width as usize), dim())),
            area,
        );
    }
}

/// What the turn changed, for everyone it touched.
fn did(f: &mut Frame, area: Rect, x: &Explained) {
    let who = name(x.before.players[x.who.idx()].color);
    let block = boxed_owned(format!("What {who}'s turn did"));
    let lines = match &x.played {
        Some(m) => {
            let after = crate::eval::successor(&x.before, x.who, m);
            ui::diff_lines(&x.before, &after)
        }
        None => vec![Line::styled("passed", dim())],
    };
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// The most-visited continuation under the move played.
fn expects(f: &mut Frame, area: Rect, x: &Explained) {
    let who = name(x.before.players[x.who.idx()].color);
    let block = boxed_owned(format!("What {who} expects next"));
    let inner_w = area.width.saturating_sub(2) as usize;
    let line = x.why.as_ref().and_then(|why| {
        let (played, _) = played_and_rival(why, x.played.as_ref());
        played.map(|(_, l)| l)
    });
    let mut lines: Vec<Line<'static>> = Vec::new();
    match line {
        Some(l) if !l.next.is_empty() => {
            for r in &l.next {
                let st = seat_style(&x.before, r.who).add_modifier(Modifier::BOLD);
                let own = if r.who == x.who { " (its own next turn)" } else { "" };
                let tail = format!("  {:.0}% · n={}{own}", 100.0 * r.share, r.visits);
                let text_w = inner_w.saturating_sub(3 + tail.chars().count());
                lines.push(Line::from(vec![
                    Span::styled(format!("{} ", x.before.players[r.who.idx()].color), st),
                    Span::raw(format!(" {}", fit(&reply_text(r), text_w))),
                    Span::styled(tail, dim()),
                ]));
            }
            lines.push(Line::styled(
                "% = of the sims that reached that turn, the share that played it",
                dim(),
            ));
        }
        Some(_) => lines.push(Line::styled(
            "The search did not look past this turn: its budget went into the turn itself.",
            dim(),
        )),
        None => lines.push(Line::styled("No search to read.", dim())),
    }
    f.render_widget(Paragraph::new(lines).block(block), area);
}
