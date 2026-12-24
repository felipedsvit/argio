//! A aba de opções da faixa: o que se faz com o desenho, e não o que se põe nele. Cada botão chama a
//! mesma ação do menu, do atalho ou da barra de estado.

use super::families::Group;
use super::{ADVANCE, PRINT, REDO, SECOND, START, STOP, UNDO, Window, keys, shortcut};
use crate::canvas::{Canvas, Tool};
use crate::i18n::Texts;
use crate::icons::Icon;
use argio_app::Action;
use argio_app::editor::{Edit, Selection};
use argio_app::files::Disk;
use eframe::egui::{Key, KeyboardShortcut, Modifiers, PointerButton, Response, Ui};

/// Uma ação da aba.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Select,
    Move,
    Rotate,
    Remove,
    Undo,
    Redo,
    Pan,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Fit,
    ZoomWindow,
    ZoomSelection,
    Simulate,
    Advance,
    Arrange,
    Reroute,
    Grid,
    Numbers,
    Values,
    Layers,
    Export,
    Print,
}

impl Command {
    /// As ações do grupo, na ordem da faixa. Um grupo de tipos não tem nenhuma.
    pub(super) const fn of(group: Group) -> &'static [Self] {
        match group {
            Group::Modify => {
                &[Self::Select, Self::Move, Self::Rotate, Self::Remove, Self::Undo, Self::Redo]
            }
            Group::Zoom => &[
                Self::Fit,
                Self::ZoomIn,
                Self::ZoomOut,
                Self::ZoomWindow,
                Self::ZoomSelection,
                Self::ZoomReset,
                Self::Pan,
            ],
            Group::Simulation => &[Self::Simulate, Self::Advance],
            Group::Tidy => &[Self::Arrange, Self::Reroute],
            Group::Show => &[Self::Grid, Self::Numbers, Self::Values, Self::Layers],
            Group::Sheet => &[Self::Export, Self::Print],
            Group::Ac
            | Group::Dc
            | Group::Conductors
            | Group::Joints
            | Group::Terminals
            | Group::Fuses
            | Group::Disconnectors
            | Group::Breakers
            | Group::MotorProtection
            | Group::Surge
            | Group::Contactors
            | Group::Switches
            | Group::Contacts
            | Group::Actuators
            | Group::Motors
            | Group::Coils
            | Group::Signals
            | Group::Power
            | Group::Inductive
            | Group::Capacitive
            | Group::Photoelectric
            | Group::Magnetic
            | Group::Proximity
            | Group::Physical => &[],
        }
    }

    /// Quantas das primeiras ações do grupo são botões grandes. Um grupo de tipos responde zero.
    pub(super) const fn large(group: Group) -> usize {
        match group {
            Group::Modify => 2,
            Group::Zoom | Group::Simulation | Group::Tidy | Group::Show | Group::Sheet => 1,
            Group::Ac
            | Group::Dc
            | Group::Conductors
            | Group::Joints
            | Group::Terminals
            | Group::Fuses
            | Group::Disconnectors
            | Group::Breakers
            | Group::MotorProtection
            | Group::Surge
            | Group::Contactors
            | Group::Switches
            | Group::Contacts
            | Group::Actuators
            | Group::Motors
            | Group::Coils
            | Group::Signals
            | Group::Power
            | Group::Inductive
            | Group::Capacitive
            | Group::Photoelectric
            | Group::Magnetic
            | Group::Proximity
            | Group::Physical => 0,
        }
    }

    /// A ferramenta que fica na mão, se a ação for uma.
    const fn tool(self) -> Option<Tool> {
        match self {
            Self::Select => Some(Tool::Select),
            Self::Move => Some(Tool::Move(None)),
            Self::Pan => Some(Tool::Pan),
            Self::ZoomWindow => Some(Tool::Zoom(None)),
            Self::Rotate
            | Self::Remove
            | Self::Undo
            | Self::Redo
            | Self::ZoomIn
            | Self::ZoomOut
            | Self::ZoomReset
            | Self::Fit
            | Self::ZoomSelection
            | Self::Simulate
            | Self::Advance
            | Self::Arrange
            | Self::Reroute
            | Self::Grid
            | Self::Numbers
            | Self::Values
            | Self::Layers
            | Self::Export
            | Self::Print => None,
        }
    }

    pub(super) const fn icon(self, running: bool) -> Icon {
        match self {
            Self::Select => Icon::Pointer,
            Self::Move => Icon::Move,
            Self::Rotate => Icon::Rotate,
            Self::Remove => Icon::Delete,
            Self::Undo => Icon::Undo,
            Self::Redo => Icon::Redo,
            Self::Pan => Icon::Pan,
            Self::ZoomIn => Icon::ZoomIn,
            Self::ZoomOut => Icon::ZoomOut,
            Self::ZoomReset => Icon::ZoomReset,
            Self::Fit => Icon::Fit,
            Self::ZoomWindow => Icon::ZoomWindow,
            Self::ZoomSelection => Icon::ZoomSelection,
            Self::Simulate if running => Icon::Stop,
            Self::Simulate => Icon::Run,
            Self::Advance => Icon::Step,
            Self::Arrange => Icon::Arrange,
            Self::Reroute => Icon::Wire,
            Self::Grid => Icon::Grid,
            Self::Numbers => Icon::Numbers,
            Self::Values => Icon::Values,
            Self::Layers => Icon::Layers,
            Self::Export => Icon::ExportPdf,
            Self::Print => Icon::Print,
        }
    }

    const fn shortcut(self, running: bool) -> Option<KeyboardShortcut> {
        match self {
            Self::Move => Some(shortcut(Modifiers::NONE, Key::M)),
            Self::Rotate => Some(shortcut(Modifiers::NONE, Key::R)),
            Self::Remove => Some(shortcut(Modifiers::NONE, Key::Delete)),
            Self::Undo => Some(UNDO),
            Self::Redo => Some(REDO),
            Self::Simulate if running => Some(STOP),
            Self::Simulate => Some(START),
            Self::Advance => Some(ADVANCE),
            Self::Print => Some(PRINT),
            Self::Select
            | Self::Pan
            | Self::ZoomIn
            | Self::ZoomOut
            | Self::ZoomReset
            | Self::Fit
            | Self::ZoomWindow
            | Self::ZoomSelection
            | Self::Arrange
            | Self::Reroute
            | Self::Grid
            | Self::Numbers
            | Self::Values
            | Self::Layers
            | Self::Export => None,
        }
    }

    /// O texto embaixo do ícone, quando o nome não cabe nele.
    pub(super) fn short(self, texts: Texts) -> Option<&'static str> {
        match self {
            Self::ZoomReset => Some("100%"),
            Self::Grid => Some(texts.short_grid()),
            Self::Numbers => Some(texts.short_numbers()),
            Self::Values => Some(texts.short_values()),
            Self::Fit => Some(texts.short_fit()),
            Self::Select
            | Self::Move
            | Self::Rotate
            | Self::Remove
            | Self::Undo
            | Self::Redo
            | Self::Pan
            | Self::ZoomIn
            | Self::ZoomOut
            | Self::ZoomWindow
            | Self::ZoomSelection
            | Self::Simulate
            | Self::Advance
            | Self::Arrange
            | Self::Reroute
            | Self::Layers
            | Self::Export
            | Self::Print => None,
        }
    }
}

impl<D: Disk + Send + Sync + 'static> Window<D> {
    pub(super) fn command_name(&self, command: Command) -> String {
        let texts = self.texts;
        match command {
            Command::Select => texts.select_tool(),
            Command::Move => texts.move_tool(),
            Command::Rotate => texts.rotate(),
            Command::Remove => texts.remove(),
            Command::Undo => texts.undo(),
            Command::Redo => texts.redo(),
            Command::Pan => texts.pan_tool(),
            Command::ZoomIn => texts.zoom_in(),
            Command::ZoomOut => texts.zoom_out(),
            Command::ZoomReset => {
                let scale = format!("{:.0}%", self.canvas.magnification() * 100.0);
                return texts.zoom_reset(&scale);
            }
            Command::Fit => texts.fit_drawing(),
            Command::ZoomWindow => texts.zoom_window(),
            Command::ZoomSelection => texts.zoom_selection(),
            Command::Simulate if self.project().simulation().is_some() => texts.stop(),
            Command::Simulate => texts.simulate(),
            Command::Advance => texts.advance_time(),
            Command::Arrange if self.canvas.selection != Selection::default() => {
                texts.arrange_selection()
            }
            Command::Arrange => texts.arrange_all(),
            Command::Reroute => texts.reroute(),
            Command::Grid => texts.show_grid(),
            Command::Numbers => texts.show_numbers(),
            Command::Values => texts.show_values(),
            Command::Layers => texts.menu_layers(),
            Command::Export => texts.export_pdf(),
            Command::Print => texts.print(),
        }
        .to_owned()
    }

    /// O nome com o atalho, para a dica.
    pub(super) fn command_tip(&self, ui: &Ui, command: Command) -> String {
        let name = self.command_name(command);
        match command.shortcut(self.project().simulation().is_some()) {
            Some(shortcut) => format!("{name} ({})", keys(ui, shortcut)),
            None => name,
        }
    }

    /// Se o botão aparece ligado.
    pub(super) fn is_command_on(&self, command: Command) -> bool {
        let running = self.project().simulation().is_some();
        if let Some(tool) = command.tool() {
            return !running && self.has_in_hand(&tool);
        }
        match command {
            Command::Simulate => running,
            Command::Grid => !self.canvas.hide_grid,
            Command::Numbers => self.canvas.numbers,
            Command::Values => self.canvas.show_values,
            Command::Layers => self.canvas.layers.count() > 0,
            Command::Select
            | Command::Move
            | Command::Rotate
            | Command::Remove
            | Command::Undo
            | Command::Redo
            | Command::Pan
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ZoomReset
            | Command::Fit
            | Command::ZoomWindow
            | Command::ZoomSelection
            | Command::Advance
            | Command::Arrange
            | Command::Reroute
            | Command::Export
            | Command::Print => false,
        }
    }

    /// Se a ação faz algo agora. Ampliar, simular, exibir e a folha valem também na simulação.
    pub(super) fn is_command_enabled(&self, command: Command) -> bool {
        let running = self.project().simulation().is_some();
        let some = self.canvas.selection != Selection::default();
        let editor = self.project().editor();
        match command {
            Command::Select
            | Command::Move
            | Command::Pan
            | Command::ZoomWindow
            | Command::Arrange
            | Command::Reroute => !running,
            Command::Rotate => {
                let held = matches!(self.canvas.tool, Tool::Insert(..));
                !running && (held || !self.canvas.selection.components.is_empty())
            }
            Command::Remove => !running && some,
            Command::Undo => !running && editor.can_undo(),
            Command::Redo => !running && editor.can_redo(),
            Command::ZoomSelection => some,
            Command::Advance => running,
            Command::Export | Command::Print => self.has_drawing(),
            Command::ZoomIn
            | Command::ZoomOut
            | Command::ZoomReset
            | Command::Fit
            | Command::Simulate
            | Command::Grid
            | Command::Numbers
            | Command::Values
            | Command::Layers => true,
        }
    }

    /// Executa a ação do botão que acabou de ser acionado.
    pub(super) fn obey(&mut self, ui: &Ui, response: &Response, command: Command) {
        if let Some(tool) = command.tool() {
            let keyed = !response.clicked_by(PointerButton::Primary);
            let chosen = self.has_in_hand(&tool);
            self.pick_up(ui, if chosen { Tool::Select } else { tool }, keyed);
            return;
        }
        match command {
            Command::Rotate => {
                let result = self.canvas.rotate(self.workspace.project_mut());
                self.after(result);
            }
            Command::Remove => {
                let result = self.canvas.remove(self.workspace.project_mut());
                self.after(result);
            }
            Command::Undo => self.perform(&Action::Undo),
            Command::Redo => self.perform(&Action::Redo),
            Command::ZoomIn => self.canvas.zoom(1.25),
            Command::ZoomOut => self.canvas.zoom(0.8),
            Command::ZoomReset => self.canvas.zoom(1.0 / self.canvas.magnification()),
            Command::Fit => self.canvas.fit(),
            Command::ZoomSelection => {
                let document = self.workspace.project().editor().document();
                self.canvas.zoom_selection(document.document());
            }
            Command::Simulate if self.project().simulation().is_some() => {
                self.perform(&Action::Stop);
            }
            Command::Simulate => self.start(),
            Command::Advance => self.perform(&Action::Wait(SECOND)),
            Command::Arrange => self.arrange(),
            Command::Reroute => {
                let wires = self.document().wires().keys().cloned().collect();
                let wires = Selection { wires, ..Selection::default() };
                self.perform(&Action::Edit(Edit::Arrange(wires)));
            }
            Command::Grid => self.canvas.hide_grid = !self.canvas.hide_grid,
            Command::Numbers => self.canvas.numbers = !self.canvas.numbers,
            Command::Values => self.canvas.show_values = !self.canvas.show_values,
            Command::Export => self.export(),
            Command::Print => self.print(),
            // As ferramentas já saíram acima, e as camadas abrem uma lista.
            Command::Select
            | Command::Move
            | Command::Pan
            | Command::ZoomWindow
            | Command::Layers => {}
        }
        // Um botão que se desliga perderia o foco.
        if !self.is_command_enabled(command) {
            ui.memory_mut(|memory| memory.request_focus(Canvas::id()));
        }
        ui.ctx().request_repaint();
    }
}
