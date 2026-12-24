//! Medidas compartilhadas pelos símbolos, em unidades de grade, com o símbolo na vertical e sem
//! rotação. O centro do componente é a origem, e `y` cresce para baixo.
//!
//! Só estão aqui as medidas que mais de um símbolo usa ou que outra parte da janela precisa
//! conhecer. Os detalhes de um único desenho ficam junto dele.

/// Distância do centro a cada terminal. Deve ser a do catálogo, conferida em teste.
pub const TERMINAL_Y: f32 = 2.0;

/// Altura do contato fixo e do pivô da lâmina, acima e abaixo do centro.
pub const CONTACT_Y: f32 = 0.8;

/// Quanto a ponta de uma lâmina aberta se afasta para a esquerda.
pub const CONTACT_GAP: f32 = 0.75;

/// Espessura nominal do traço, em unidades de grade. Símbolos e cabos usam a mesma, para que o
/// desenho tenha um só peso de linha.
pub const LINE_WIDTH: f32 = 0.11;

/// Menor e maior espessura do traço na tela, em pixels.
const LINE_MIN_PX: f32 = 1.0;
const LINE_MAX_PX: f32 = 4.0;

/// Quantas vezes o traço grosso, da lâmina fechada, é mais largo que o normal.
pub const THICK_LINE_FACTOR: f32 = 2.2;

/// Teto da lâmina grossa na tela, em pixels. Sem ele, o zoom alto deixaria a lâmina pesada demais.
pub const THICK_LINE_MAX_PX: f32 = 6.0;

/// Espessura do traço na tela, em pixels, para `scale` pixels por unidade de grade. Vale para
/// símbolos e cabos.
pub fn line_px(scale: f32) -> f32 {
    (scale * LINE_WIDTH).clamp(LINE_MIN_PX, LINE_MAX_PX)
}

/// Comprimento de cada traço e de cada intervalo da linha tracejada.
pub const DASH_LENGTH: f32 = 0.2;

/// Posição do acionamento em repouso.
pub const ACTUATOR_X: f32 = -1.5;

/// Posição do acionamento pressionado ou retido, mais perto da lâmina.
pub const OPERATED_ACTUATOR_X: f32 = -1.1;

/// Meia altura das cabeças de acionamento retas, como a do botão.
pub const ACTUATOR_HALF_HEIGHT: f32 = 0.5;

/// Meia diagonal do losango do detector e raio da cúpula do cogumelo.
pub const DETECTOR_RADIUS: f32 = 0.55;

/// Largura do retângulo da bobina.
pub const COIL_WIDTH: f32 = 2.0;

/// Altura do retângulo da bobina.
pub const COIL_HEIGHT: f32 = 1.2;

/// Raio do círculo da lâmpada.
pub const LAMP_RADIUS: f32 = 0.85;

/// Meia largura mínima da área sensível, para que um símbolo estreito continue fácil de clicar.
pub const BODY_HALF_WIDTH: f32 = 1.2;

/// Meia altura da área sensível. Fica antes dos terminais, que têm área própria e prioridade.
pub const BODY_HALF_HEIGHT: f32 = 1.7;
