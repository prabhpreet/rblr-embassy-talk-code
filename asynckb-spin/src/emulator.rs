//! Vibe engineered emulator
//!
//! A simple keyboard matrix emulator with a text based user interface.
//!
//! This binary emulates a classic micro‑controller driven key matrix.  The
//! micro‑controller drives one output line high at a time and then reads the
//! corresponding input lines to determine which switch is closed.  To
//! facilitate testing without the physical hardware, this program exposes a
//! pair of synchronous channels: one used by the "micro‑controller" to send
//! the currently active output column, and a second used by the emulator to
//! send back the state of all input rows for that column.  The user can
//! interactively press and release keys in a grid to simulate short and long
//! button presses.
//!
//! On startup the emulator will create two `SyncSender`/`Receiver` pairs.
//! `output_tx` is given to the test harness/micro‑controller; sending an
//! index on this channel designates the currently scanned column.  The
//! emulator listens on the corresponding `output_rx` and updates its
//! internal state whenever a new column index arrives.  After updating
//! itself the emulator immediately computes the input pattern for that
//! column and sends it back on the `input_tx` channel.  The harness can
//! receive this state via `input_rx`.
//!
//! The user interface runs in raw mode.  The arrow keys move a cursor
//! around the grid.  Pressing the space bar toggles the selected key on
//! indefinitely; pressing a digit 1–9 first will set a hold duration in
//! seconds for the next toggle so that keys can be automatically released
//! after a fixed interval.  Pressing ‘0’ clears the hold duration so
//! subsequent toggles become permanent until toggled off.  Press ‘q’ to
//! quit.
//!

use crossterm::ExecutableCommand;
use crossterm::event::{self, Event, KeyCode};
use crossterm::event::{KeyEventKind, MouseButton, MouseEventKind};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use std::collections::VecDeque;
use std::io::stdout;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::task::Poll;
use std::thread::{self};
use std::time::{Duration, Instant};

// Bring in ratatui types for the new UI implementation.
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table};

/// Represents the state of an individual switch in the matrix.
#[derive(Clone, Debug)]
struct SwitchState {
    /// True if the switch is currently closed.
    pressed: bool,
    /// When `Some`, the switch will automatically be released at this time.
    release_at: Option<Instant>,
}

impl SwitchState {
    fn new() -> Self {
        Self {
            pressed: false,
            release_at: None,
        }
    }
}

/// The type of edge detected on an input line.
#[derive(Clone, Debug)]
pub enum Edge {
    /// A rising edge signifies that a previously inactive input line has
    /// become active (closed) due to a pressed key bridging it to one or
    /// more active output lines.
    Rising,
    /// A falling edge signifies that a previously active input line has
    /// gone inactive, either because the key was released or because the
    /// corresponding output line was turned off.
    Falling,
}

/// An event on an input line.  The `row` field refers to the index of
/// the input line (0‑based), and `edge` identifies whether the transition
/// was rising or falling.
#[derive(Clone, Debug)]
pub struct InputEvent {
    row: usize,
    edge: Edge,
}
pub enum EmuInputEvent {
    InputEvent(InputEvent),
    WakerEnqueueEdge {
        row: usize,
        waker: core::task::Waker,
    },
}

#[derive(Clone, Debug)]
pub struct OutputEvent {
    pub col: usize,
    pub value: bool,
}

pub struct EmuInput {
    sender: std::sync::mpsc::SyncSender<EmuInputEvent>,
    row: usize,
    state: std::sync::Arc<AtomicBool>,
}

impl EmuInput {
    fn new<const N: usize>(
        tx: std::sync::mpsc::SyncSender<EmuInputEvent>,
        rx: Receiver<EmuInputEvent>,
    ) -> [EmuInput; N] {
        let state = std::sync::Arc::new(AtomicBool::new(false));
        let sclone = state.clone();
        let _handle = thread::spawn(move || {
            let mut pending_wakers: [Vec<core::task::Waker>; N] = [const { Vec::new() }; N];
            while let Ok(event) = rx.recv() {
                match event {
                    EmuInputEvent::InputEvent(InputEvent { row, edge }) => {
                        state.store(
                            match edge {
                                Edge::Rising => true,
                                Edge::Falling => false,
                            },
                            Ordering::Relaxed,
                        );

                        for waker in pending_wakers[row].drain(..) {
                            waker.wake();
                        }
                    }
                    EmuInputEvent::WakerEnqueueEdge { waker, row } => {
                        pending_wakers[row].push(waker);
                    }
                }
            }
        });

        std::array::from_fn(|i| EmuInput {
            sender: tx.clone(),
            state: sclone.clone(),
            row: i,
        })
    }
}

impl asynckb::MatrixInput for EmuInput {
    fn is_high(&self) -> bool {
        self.state.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn wait_for_any_edge(&mut self) -> impl core::future::Future<Output = ()> {
        EmuInputFuture {
            tx: self.sender.clone(),
            row: self.row,
            finished: false,
        }
    }
}

struct EmuInputFuture {
    tx: std::sync::mpsc::SyncSender<EmuInputEvent>,
    row: usize,
    finished: bool,
}

impl core::future::Future for EmuInputFuture {
    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut core::task::Context<'_>,
    ) -> core::task::Poll<Self::Output> {
        if self.finished {
            return Poll::Ready(());
        }

        self.tx
            .send(EmuInputEvent::WakerEnqueueEdge {
                row: self.row,
                waker: cx.waker().clone(),
            })
            .unwrap();

        self.as_mut().finished = true;

        Poll::Pending
    }

    type Output = ();
}

pub struct EmuOutput {
    col: usize,
    tx: std::sync::mpsc::SyncSender<OutputEvent>,
}

impl EmuOutput {
    fn new<const N: usize>(tx: std::sync::mpsc::SyncSender<OutputEvent>) -> [Self; N] {
        std::array::from_fn(|i| EmuOutput {
            col: i,
            tx: tx.clone(),
        })
    }
}

impl asynckb::MatrixOutput for EmuOutput {
    fn set_high(&mut self) {
        self.tx.send(OutputEvent {
            col: self.col,
            value: true,
        });
    }
    fn set_low(&mut self) {
        self.tx.send(OutputEvent {
            col: self.col,
            value: false,
        });
    }
}

static LOGTX: OnceLock<SyncSender<String>> = OnceLock::new();

#[unsafe(no_mangle)]
fn __rprint(s: &str) {
    LOGTX.get().unwrap().send(s.to_string()).unwrap();
}

/// Initializes the matrix emulator.
///
/// Returns a tuple containing the sender that test code uses to drive
/// output lines, the receiver the test code uses to read input lines, and
/// the join handle of the emulator thread.  The emulator will terminate
/// when the user exits the UI (by pressing 'q') or if either end of the
/// channels is closed.
pub fn init_emulator<const NI: usize, const NO: usize>() -> ([EmuOutput; NO], [EmuInput; NI]) {
    // Channel used by the harness to send the on/off state of each output
    // line to the emulator.  A zero‑buffered synchronous channel ensures
    // that the harness blocks until the emulator has consumed the update.
    let (output_tx, output_rx) = mpsc::sync_channel::<OutputEvent>(0);

    // Channel used by the emulator to send input edge events back to the
    // harness.  Events are sent via an asynchronous channel internally
    // before being forwarded on the synchronous channel, so this is also
    // zero‑buffered.
    let (input_tx, input_rx) = mpsc::sync_channel::<EmuInputEvent>(0);
    // Channel for firmware logs.  The harness can send arbitrary strings to
    // be displayed in the emulator UI.  We use a zero‑buffered channel here
    // so that the harness waits until the emulator has consumed the log
    // (preventing flooding), but this can be changed to an unbounded
    // channel if desired.
    let (log_tx, log_rx) = mpsc::sync_channel::<String>(0);

    LOGTX.set(log_tx).unwrap();

    let input_tx_clone = input_tx.clone();
    let _handle = thread::spawn(move || run_emulator(NO, NI, output_rx, input_tx_clone, log_rx));
    (EmuOutput::new(output_tx), EmuInput::new(input_tx, input_rx))
}

/// Top level event loop for the emulator thread.  Sets up the terminal,
/// handles keyboard input, redraws the display and communicates with the
/// scanning code over the provided channels.
fn run_emulator(
    n_outputs: usize,
    n_inputs: usize,
    output_rx: Receiver<OutputEvent>,
    input_tx: SyncSender<EmuInputEvent>,
    log_rx: Receiver<String>,
) {
    // Initialise state: matrix of switches, cursor position and hold
    // duration.  The hold duration, when set, indicates how long a key
    // remains pressed before automatically being released.  A `None` hold
    // duration means toggling acts as an on/off switch.
    let mut switches: Vec<Vec<SwitchState>> = (0..n_inputs)
        .map(|_| (0..n_outputs).map(|_| SwitchState::new()).collect())
        .collect();
    let mut cursor_row: usize = 0;
    let mut cursor_col: usize = 0;
    // Default automatic hold time in milliseconds.  None means momentary
    // presses default to 200 ms.  Users can override with digit keys.
    let mut hold_time_ms: Option<u64> = Some(200);
    // On/off state of each output line as driven by the harness.
    let mut active_outputs: Vec<bool> = vec![false; n_outputs];
    // Previous computed input state for each row.  Used to detect edges.
    let mut prev_input_active: Vec<bool> = vec![false; n_inputs];
    // Used to display messages to the user.
    let mut message_queue: VecDeque<String> = VecDeque::new();
    // Queue of firmware log messages received from the harness.  These are
    // displayed in a dedicated area of the UI.  We retain a limited
    // history of logs to avoid unbounded growth.
    let mut firmware_logs: VecDeque<String> = VecDeque::new();
    // Channel used internally to queue input events without blocking the UI
    // thread.  The event sender thread reads from this channel and
    // forwards events to the synchronous `input_tx` channel provided to
    // the harness.
    let (event_q_tx, event_q_rx) = mpsc::channel::<InputEvent>();
    // Spawn a thread to forward input events to the harness.  This
    // decouples the UI from potential blocking on the synchronous
    // `input_tx`.
    let forwarder = thread::spawn(move || {
        for event in event_q_rx {
            if input_tx.send(EmuInputEvent::InputEvent(event)).is_err() {
                break;
            }
        }
    });

    // Function to compute input state and queue edge events when it
    // changes.  This closure captures `active_outputs`, `switches`,
    // `prev_input_active` and `event_q_tx` by mutable reference.
    let mut compute_and_send_edges =
        |active_outputs: &Vec<bool>,
         prev_input_active: &mut Vec<bool>,
         switches: &Vec<Vec<SwitchState>>,
         event_q_tx: &mpsc::Sender<InputEvent>| {
            // Determine current state for each input row.
            let n_rows = switches.len();
            let n_cols = active_outputs.len();
            let mut current: Vec<bool> = vec![false; n_rows];
            for row in 0..n_rows {
                for col in 0..n_cols {
                    if active_outputs[col] && switches[row][col].pressed {
                        current[row] = true;
                        break;
                    }
                }
            }
            // Compare with previous state and queue edge events for rows that
            // changed.
            for row in 0..n_rows {
                if current[row] != prev_input_active[row] {
                    let edge = if current[row] {
                        Edge::Rising
                    } else {
                        Edge::Falling
                    };
                    let _ = event_q_tx.send(InputEvent { row, edge });
                    prev_input_active[row] = current[row];
                }
            }
        };

    // Enter raw mode, alternate screen and enable mouse capture for full screen drawing and input.
    terminal::enable_raw_mode().unwrap();
    let mut std_out = stdout();
    std_out
        .execute(EnterAlternateScreen)
        .unwrap()
        .execute(crossterm::event::EnableMouseCapture)
        .unwrap();
    // Set up ratatui terminal using a Crossterm backend.  The backend
    // wraps our stdout, so subsequent drawing operations go through
    // ratatui rather than manual queueing.
    let backend = CrosstermBackend::new(std_out);
    let mut terminal = Terminal::new(backend).unwrap();
    // Clear the terminal on first render.
    terminal.clear().unwrap();

    // Precompute the width of the row label column based on the number of
    // digits in the largest row number.  We add one extra space as
    // padding so that the first cell aligns consistently across rows.
    let row_label_width: u16 = {
        let digits = n_inputs.to_string().len();
        // At least one space of padding after the number
        (digits as u16) + 1
    };

    // Helper to convert a column index into a label (A, B, ..., Z, AA, AB,...)
    fn col_label(mut index: usize) -> String {
        let mut label = String::new();
        loop {
            let rem = index % 26;
            label.insert(0, (b'A' + rem as u8) as char);
            index /= 26;
            if index == 0 {
                break;
            }
            index -= 1;
        }
        label
    }

    // Main loop: poll for UI events and channel messages.  The loop
    // continues until the user presses 'q' or both channels close.
    'outer: loop {
        // 1. Handle timed releases.  When a switch has a `release_at`
        // timestamp that has expired, reset its pressed state.
        let now = Instant::now();
        for row in 0..n_inputs {
            for col in 0..n_outputs {
                if let Some(release_at) = switches[row][col].release_at {
                    if now >= release_at {
                        switches[row][col].pressed = false;
                        switches[row][col].release_at = None;
                        // Recompute input edges because a key release may
                        // change input lines.
                        compute_and_send_edges(
                            &active_outputs,
                            &mut prev_input_active,
                            &switches,
                            &event_q_tx,
                        );
                    }
                }
            }
        }

        // 2. Service any pending output state updates from the harness.
        // Drain the channel to only process the most recent state.
        let mut refreshed_output = false;
        while let Ok(OutputEvent { col, value }) = output_rx.try_recv() {
            active_outputs[col] = value;
            refreshed_output = true;
        }
        if refreshed_output {
            // Recompute input edges because changing output lines changes
            // connectivity.
            compute_and_send_edges(
                &active_outputs,
                &mut prev_input_active,
                &switches,
                &event_q_tx,
            );
        }

        // 2b. Drain any firmware log messages.  We store a limited number of
        // recent messages and drop the oldest when the buffer gets too
        // large.  Adjust the maximum buffer size as desired.
        while let Ok(log) = log_rx.try_recv() {
            firmware_logs.push_back(log);
            if firmware_logs.len() > 100 {
                firmware_logs.pop_front();
            }
        }

        // 3. Poll for keyboard and mouse events with a small timeout so we
        // regularly refresh the display and process timed releases.  We
        // do not block indefinitely.
        while event::poll(Duration::from_millis(10)).unwrap() {
            match event::read().unwrap() {
                Event::Key(key_event) => {
                    // Only handle key press events.  Ignore release and repeat.
                    if key_event.kind == KeyEventKind::Press {
                        match key_event.code {
                            KeyCode::Char('q') => {
                                // Exit the UI gracefully.
                                break 'outer;
                            }
                            KeyCode::Left => {
                                if cursor_col > 0 {
                                    cursor_col -= 1;
                                }
                            }
                            KeyCode::Right => {
                                if cursor_col + 1 < n_outputs {
                                    cursor_col += 1;
                                }
                            }
                            KeyCode::Up => {
                                if cursor_row > 0 {
                                    cursor_row -= 1;
                                }
                            }
                            KeyCode::Down => {
                                if cursor_row + 1 < n_inputs {
                                    cursor_row += 1;
                                }
                            }
                            KeyCode::Char(' ') => {
                                // Keyboard space toggles the selected switch.
                                let switch = &mut switches[cursor_row][cursor_col];
                                if !switch.pressed {
                                    switch.pressed = true;
                                    let ms = hold_time_ms.unwrap_or(200);
                                    switch.release_at =
                                        Some(Instant::now() + Duration::from_millis(ms));
                                    message_queue.push_back(format!(
                                        "Key ({}, {}) pressed for {} ms",
                                        cursor_row + 1,
                                        cursor_col + 1,
                                        ms
                                    ));
                                } else {
                                    switch.pressed = false;
                                    switch.release_at = None;
                                    message_queue.push_back(format!(
                                        "Key ({}, {}) toggled off",
                                        cursor_row + 1,
                                        cursor_col + 1
                                    ));
                                }
                                // Recompute input edges due to key change.
                                compute_and_send_edges(
                                    &active_outputs,
                                    &mut prev_input_active,
                                    &switches,
                                    &event_q_tx,
                                );
                            }
                            KeyCode::Char(c) if c.is_ascii_digit() => {
                                // Number keys set the hold duration in seconds.  0
                                // resets to default momentary (200 ms).
                                let digit = c.to_digit(10).unwrap();
                                if digit == 0 {
                                    hold_time_ms = Some(200);
                                    message_queue.push_back(
                                        "Hold duration reset to default (200 ms)".to_string(),
                                    );
                                } else {
                                    hold_time_ms = Some((digit as u64) * 1000);
                                    message_queue.push_back(format!(
                                        "Hold duration set to {} seconds",
                                        digit
                                    ));
                                }
                            }
                            KeyCode::Char('h') => {
                                // Display help message.
                                message_queue.push_back(
                                    "Use arrow keys to move, space to press, digits 1-9 to set hold seconds (0 resets to 200ms), click to press. q to quit.".to_string(),
                                );
                            }
                            _ => {}
                        }
                    }
                }
                Event::Mouse(me) => {
                    match me.kind {
                        MouseEventKind::Down(MouseButton::Left) => {
                            // Determine which cell, if any, was clicked.  We
                            // calculate the bounding boxes for each cell.
                            // Use the precomputed row label width.  The grid
                            // starts immediately after the row labels.
                            let col_label_height: u16 = 1;
                            let cell_width: u16 = 3;
                            let grid_origin_x: u16 = row_label_width;
                            let grid_origin_y: u16 = col_label_height;
                            let mouse_x = me.column;
                            let mouse_y = me.row;
                            // Determine clicked cell
                            if mouse_y >= grid_origin_y
                                && (mouse_y as usize - grid_origin_y as usize) < n_inputs
                            {
                                let row = (mouse_y - grid_origin_y) as usize;
                                let x = mouse_x;
                                if x >= grid_origin_x {
                                    let col = ((x - grid_origin_x) / cell_width) as usize;
                                    if col < n_outputs {
                                        // Accept click if within cell boundaries
                                        let col_start = grid_origin_x + (col as u16) * cell_width;
                                        let col_end = col_start + cell_width - 1;
                                        if x >= col_start && x <= col_end {
                                            // Press the corresponding key momentarily
                                            let switch = &mut switches[row][col];
                                            if !switch.pressed {
                                                switch.pressed = true;
                                                let ms = hold_time_ms.unwrap_or(200);
                                                switch.release_at = Some(
                                                    Instant::now() + Duration::from_millis(ms),
                                                );
                                                message_queue.push_back(format!(
                                                    "Mouse press ({}, {}) for {} ms",
                                                    row + 1,
                                                    col + 1,
                                                    ms
                                                ));
                                                // Recompute input edges due to key change.
                                                compute_and_send_edges(
                                                    &active_outputs,
                                                    &mut prev_input_active,
                                                    &switches,
                                                    &event_q_tx,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        // 4. Redraw the interface using ratatui.  Build a table for the matrix and a status/messages paragraph.
        terminal
            .draw(|f| {
                // Layout constants: how many rows to allocate for the status and log areas.
                let status_height: u16 = 5;
                let log_height: u16 = 5;
                // Split the screen into a matrix area, a status area and a log area.
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints(
                        [
                            Constraint::Min(0),                // matrix area grows to fill
                            Constraint::Length(status_height), // status/messages area
                            Constraint::Length(log_height),    // firmware log area
                        ]
                        .as_ref(),
                    )
                    .split(f.size());

                // Build the header row: blank cell followed by column labels.  We
                // highlight columns that are driven high by the harness (active_outputs).
                let mut header_cells = Vec::with_capacity(n_outputs + 1);
                header_cells
                    .push(Cell::from("").style(Style::default().add_modifier(Modifier::BOLD)));
                for col in 0..n_outputs {
                    let label = col_label(col);
                    let mut style = Style::default().add_modifier(Modifier::BOLD);
                    if active_outputs[col] {
                        style = style.fg(Color::Red);
                    }
                    header_cells.push(Cell::from(label).style(style));
                }
                let header = Row::new(header_cells);

                // Generate one Row per input line.  Each row begins with the row index,
                // optionally highlighted when the corresponding input line is active.
                // Each cell uses a dark background when pressed and reversed video
                // to indicate the current cursor position.
                let mut body_rows = Vec::with_capacity(n_inputs);
                for row in 0..n_inputs {
                    let mut cells = Vec::with_capacity(n_outputs + 1);
                    let mut row_style = Style::default().add_modifier(Modifier::BOLD);
                    if prev_input_active[row] {
                        row_style = row_style.fg(Color::Green);
                    }
                    cells.push(Cell::from((row + 1).to_string()).style(row_style));
                    for col in 0..n_outputs {
                        let switch = &switches[row][col];
                        let mut style = if switch.pressed {
                            Style::default().fg(Color::White).bg(Color::Green)
                        } else {
                            Style::default().fg(Color::DarkGray)
                        };
                        if row == cursor_row && col == cursor_col {
                            style = style.add_modifier(Modifier::REVERSED);
                        }
                        let symbol = if switch.pressed { '●' } else { '○' };
                        cells.push(Cell::from(symbol.to_string()).style(style));
                    }
                    body_rows.push(Row::new(cells));
                }
                // Each column in the table has a fixed width: the first
                // column (row labels) uses our precomputed width, and each
                // switch cell uses a 3‑character width.  Column spacing is set
                // to zero to pack cells closely together.
                let mut widths = Vec::with_capacity(n_outputs + 1);
                widths.push(Constraint::Length(row_label_width));
                for _ in 0..n_outputs {
                    widths.push(Constraint::Length(3));
                }
                let table = Table::new(body_rows, widths.clone())
                    .header(header)
                    .block(Block::default().borders(Borders::NONE))
                    .column_spacing(0);
                f.render_widget(table, chunks[0]);

                // Build the status and message lines.  We display hold
                // duration, a list of active outputs (converted to labels), the
                // current cursor location, and the last few messages from the
                // message_queue.  The status area is limited to a fixed number
                // of lines; any unused lines are filled with blanks.
                let hold_str = if let Some(ms) = hold_time_ms {
                    format!("Hold: {} ms", ms)
                } else {
                    "Hold: default".to_string()
                };
                let active_list: Vec<String> = active_outputs
                    .iter()
                    .enumerate()
                    .filter(|&(_, &on)| on)
                    .map(|(col, _)| col_label(col))
                    .collect();
                let active_str = if active_list.is_empty() {
                    "none".to_string()
                } else {
                    active_list.join(", ")
                };
                // Build a vector of Line objects for the status area.  Each
                // Line corresponds to a single row of text in the paragraph.
                let mut lines: Vec<Line> = Vec::new();
                lines.push(Line::from(format!(
                    "{} | Active outputs: {} | Cursor: ({}, {})",
                    hold_str,
                    active_str,
                    cursor_row + 1,
                    cursor_col + 1
                )));
                // Show up to 3 recent messages
                let max_msgs = 3;
                let msg_start = message_queue.len().saturating_sub(max_msgs);
                for msg in message_queue.iter().skip(msg_start) {
                    lines.push(Line::from(msg.clone()));
                }
                // Fill remaining lines with blanks to maintain a fixed height
                while lines.len() < 5 {
                    lines.push(Line::from(String::new()));
                }
                let paragraph = Paragraph::new(lines).block(Block::default());
                f.render_widget(paragraph, chunks[1]);

                // Draw firmware logs in the bottom area.  Display up to `log_height`
                // of the most recent log messages.
                let mut log_lines: Vec<Line> = Vec::new();
                // We skip older logs if there are more than we can display.
                let available = log_height as usize;
                let start = firmware_logs.len().saturating_sub(available);
                for log in firmware_logs.iter().skip(start) {
                    log_lines.push(Line::from(log.clone()));
                }
                // Fill remaining lines with blanks to maintain a fixed height.
                while log_lines.len() < available {
                    log_lines.push(Line::from(String::new()));
                }
                let log_paragraph = Paragraph::new(log_lines).block(Block::default());
                f.render_widget(log_paragraph, chunks[2]);
            })
            .unwrap();
    }
    // Restore the terminal.  We call disable mouse capture and leave the
    // alternate screen using a fresh stdout handle because the original
    // stdout was moved into the Crossterm backend.  Disable raw mode
    // afterwards.
    {
        let mut out = stdout();
        out.execute(crossterm::event::DisableMouseCapture).unwrap();
        out.execute(LeaveAlternateScreen).unwrap();
    }
    terminal::disable_raw_mode().unwrap();
    // Drop event queue transmitter so that forwarder exits
    drop(event_q_tx);
    forwarder.join().ok();
    std::process::exit(0);
}
