use crate::{
    model::{MouseButton, RequirementWarning, Setup, Task, level_name},
    profiles::InputDevice,
};
use serde::{Deserialize, Serialize};
use std::cell::Cell;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Language {
    #[default]
    En,
    PtBr,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::En, Self::PtBr];

    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::PtBr => "Português (Brasil)",
        }
    }
}

thread_local! { static LANGUAGE: Cell<Language> = const { Cell::new(Language::En) }; }

pub(super) fn set(language: Language) {
    LANGUAGE.set(language);
}

pub(super) fn current() -> Language {
    LANGUAGE.get()
}

pub(super) fn portuguese() -> bool {
    matches!(current(), Language::PtBr)
}

pub(super) fn text<'a>(english: &'a str, translated: &'a str) -> &'a str {
    if portuguese() { translated } else { english }
}

macro_rules! tr {
    ($english:literal, $portuguese:literal) => {
        $crate::platform::localize::text($english, $portuguese)
    };
}

macro_rules! trf {
    ($english:literal, $portuguese:literal $(, $($args:tt)*)?) => {
        if $crate::platform::localize::portuguese() {
            format!($portuguese $(, $($args)*)?)
        } else {
            format!($english $(, $($args)*)?)
        }
    };
}

pub(super) fn task_label(task: Task) -> &'static str {
    text(
        task.label(),
        match task {
            Task::Point => "Apontar e clicar",
            Task::Read => "Clicar e ler",
            Task::Double => "Clique duplo",
            Task::Hold => "Manter botão pressionado",
            Task::Drag => "Arrastar e soltar com o mouse",
            Task::ScrollVertical => "Rolagem vertical",
            Task::ScrollHorizontal => "Rolagem horizontal",
            Task::CopyEnglish => "Copiar em inglês",
            Task::CopyPortuguese => "Copiar em português (Brasil)",
            Task::CopyFrench => "Copiar em francês",
            Task::Edit => "Corrigir uma frase",
            Task::Tap => "Toque",
            Task::DoubleTap => "Toque duplo",
            Task::TouchHold => "Tocar e segurar",
            Task::TouchDrag => "Arrastar e soltar por toque",
            Task::Swipe => "Deslizar rapidamente",
            Task::Pan => "Deslizar e parar",
            Task::Pinch => "Fechar os dedos",
            Task::Spread => "Afastar os dedos",
            Task::RotateLeft => "Girar para a esquerda",
            Task::RotateRight => "Girar para a direita",
            Task::TwoFingerPan => "Deslizar com dois dedos",
            Task::Transform => "Ampliar, girar e mover",
            Task::MultiTap => "Tocar com três dedos",
            Task::MultiSwipe => "Deslizar com três dedos",
            Task::EdgeSwipe => "Deslizar a partir da borda",
            Task::Dropdown => "Lista suspensa",
            Task::FocusAndType => "Ativar o campo e digitar",
        },
    )
}

pub(super) fn task_instruction(task: Task) -> &'static str {
    text(
        task.instruction(),
        match task {
            Task::Point => "Pare no marcador inicial e clique no alvo quando aparecer.",
            Task::Read => "Clique no alvo e leia o resultado no seu ritmo.",
            Task::Double => "Clique duas vezes no alvo quando ele aparecer.",
            Task::Hold | Task::TouchHold => "Pressione o alvo e solte quando ele mudar de cor.",
            Task::Drag | Task::TouchDrag => "Arraste a peça até a área demarcada.",
            Task::ScrollVertical => "Role na vertical até a linha indicada e selecione-a.",
            Task::ScrollHorizontal => "Use a rolagem horizontal para encontrar a peça indicada.",
            Task::CopyEnglish | Task::CopyPortuguese | Task::CopyFrench => {
                "Copie a frase no seu ritmo e envie quando terminar."
            }
            Task::Edit => "Corrija a frase no campo para que fique igual ao enunciado e envie.",
            Task::Tap => "Toque no alvo quando estiver pronto.",
            Task::DoubleTap => "Toque duas vezes no alvo.",
            Task::Swipe => "Deslize rapidamente o cartão na direção da seta.",
            Task::Pan => "Deslize o cartão até a área demarcada e solte.",
            Task::Pinch => "Aproxime dois dedos para reduzir a peça.",
            Task::Spread => "Afaste dois dedos para ampliar a peça.",
            Task::RotateLeft => "Gire a peça no sentido anti-horário com dois dedos.",
            Task::RotateRight => "Gire a peça no sentido horário com dois dedos.",
            Task::TwoFingerPan => "Use dois dedos para mover a peça até a área demarcada.",
            Task::Transform => "Mova, gire e redimensione a peça até encaixá-la no contorno.",
            Task::MultiTap => "Toque com três dedos juntos e depois levante-os.",
            Task::MultiSwipe => "Deslize três dedos na direção da seta.",
            Task::EdgeSwipe => "Deslize do alvo próximo à borda para dentro da tela.",
            Task::Dropdown => "Abra a lista e escolha a opção indicada.",
            Task::FocusAndType => "Ative o campo da forma indicada e copie a frase.",
        },
    )
}

pub(super) fn setup_label(setup: Setup) -> &'static str {
    text(
        setup.label(),
        match setup {
            Setup::Single => "Uma tela",
            Setup::Multi => "Várias telas",
            Setup::Both => "Ambas as configurações",
        },
    )
}

pub(super) fn device_label(device: InputDevice) -> &'static str {
    text(
        device.label(),
        match device {
            InputDevice::Mouse => "Mouse",
            InputDevice::Keyboard => "Teclado",
            InputDevice::Touch => "Toque",
        },
    )
}

pub(super) fn button_label(button: MouseButton) -> &'static str {
    text(
        button.label(),
        match button {
            MouseButton::Left => "esquerdo",
            MouseButton::Right => "direito",
            MouseButton::Middle => "do meio",
        },
    )
}

pub(super) fn level_label(level: usize) -> &'static str {
    text(
        level_name(level),
        [
            "Primeira luz",
            "Explorador",
            "Céu limpo",
            "Maré alta",
            "Turno da noite",
            "Horizonte aberto",
        ][(level - 1) % 6],
    )
}

pub(super) fn requirement_warning(warning: RequirementWarning) -> String {
    match warning {
        RequirementWarning::IncompatibleDisplay(task) => trf!(
            "{} needs a compatible display",
            "{} requer uma tela compatível",
            task_label(task)
        ),
        RequirementWarning::NoSharedRoute { from, to } => trf!(
            "Display {} → {} has no shared route",
            "Não há passagem entre as telas {} e {}",
            from + 1,
            to + 1
        ),
    }
}

pub(super) fn fruit(name: &str) -> &str {
    text(
        name,
        match name {
            "Apricot" => "Damasco",
            "Cherry" => "Cereja",
            "Dragon fruit" => "Pitaya",
            "Guava" => "Goiaba",
            "Kiwi" => "Kiwi",
            "Lime" => "Limão",
            "Mango" => "Manga",
            "Nectarine" => "Nectarina",
            "Pear" => "Pera",
            "Plum" => "Ameixa",
            "Quince" => "Marmelo",
            "Raspberry" => "Framboesa",
            "Tangerine" => "Tangerina",
            "Watermelon" => "Melancia",
            _ => name,
        },
    )
}

pub(super) fn read_result(value: &str) -> &str {
    text(
        value,
        match value {
            "The harbor light is green." => "A luz do porto está verde.",
            "The parcel is ready to collect." => "A encomenda está pronta para retirada.",
            "The next train leaves at 8:20." => "O próximo trem sai às 8h20.",
            _ => value,
        },
    )
}
