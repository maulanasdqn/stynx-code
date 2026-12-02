use super::{Dialect, KeyPolicy, Protocol, ProviderKind, ProviderSpec};

const LAB: ProviderSpec = ProviderSpec {
    id: "",
    label: "",
    summary: "",
    kind: ProviderKind::Lab,
    protocol: Protocol::OpenAiCompatible,
    base_url: "",
    base_url_hint: "",
    key_env: "",
    key_policy: KeyPolicy::Required,
    key_url: "",
    models: &[],
    dialect: Dialect::STANDARD,
};

pub(super) const LABS: &[ProviderSpec] = &[
    ProviderSpec {
        id: super::CLAUDE_ID,
        label: "Anthropic",
        summary: "Claude models on the native API, with thinking and prompt caching. A Claude login also works.",
        protocol: Protocol::Anthropic,
        base_url: "https://api.anthropic.com",
        key_env: "ANTHROPIC_API_KEY",
        key_url: "https://console.anthropic.com/settings/keys",
        models: &[
            "claude-opus-5-5",
            "claude-fable-5-2",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-opus-4-8",
            "claude-opus-4-6[1m]",
            "claude-sonnet-4-6",
        ],
        ..LAB
    },
    ProviderSpec {
        id: "openai",
        label: "OpenAI",
        summary: "GPT models on the Chat Completions API.",
        base_url: "https://api.openai.com/v1",
        key_env: "OPENAI_API_KEY",
        key_url: "https://platform.openai.com/api-keys",
        models: &["gpt-5.1", "gpt-5", "gpt-5-mini", "gpt-4.1"],
        dialect: Dialect::OPENAI,
        ..LAB
    },
    ProviderSpec {
        id: "gemini",
        label: "Google Gemini",
        summary: "Gemini models on the OpenAI-compatible endpoint of the Gemini API.",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        key_env: "GEMINI_API_KEY",
        key_url: "https://aistudio.google.com/apikey",
        models: &["gemini-2.5-pro", "gemini-2.5-flash", "gemini-2.5-flash-lite"],
        dialect: Dialect::LARGE_OUTPUT,
        ..LAB
    },
    ProviderSpec {
        id: "xai",
        label: "xAI",
        summary: "Grok models, with a fast model for code.",
        base_url: "https://api.x.ai/v1",
        key_env: "XAI_API_KEY",
        key_url: "https://console.x.ai",
        models: &["grok-code-fast-1", "grok-4", "grok-4-fast-reasoning"],
        ..LAB
    },
    ProviderSpec {
        id: "mistral",
        label: "Mistral AI",
        summary: "Mistral, Codestral, and Devstral models.",
        base_url: "https://api.mistral.ai/v1",
        key_env: "MISTRAL_API_KEY",
        key_url: "https://console.mistral.ai/api-keys",
        models: &["mistral-medium-latest", "codestral-latest", "mistral-large-latest", "devstral-medium-2507"],
        dialect: Dialect::STRICT,
        ..LAB
    },
    ProviderSpec {
        id: "deepseek",
        label: "DeepSeek",
        summary: "DeepSeek models, strong at reasoning and debugging.",
        base_url: "https://api.deepseek.com/v1",
        key_env: "DEEPSEEK_API_KEY",
        key_url: "https://platform.deepseek.com/api_keys",
        models: &["deepseek-v4-pro", "deepseek-v4-flash"],
        ..LAB
    },
    ProviderSpec {
        id: "qwen",
        label: "Qwen",
        summary: "Qwen models on Alibaba Cloud Model Studio (DashScope).",
        base_url: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        key_env: "QWEN_API_KEY",
        key_url: "https://modelstudio.console.alibabacloud.com",
        models: &["qwen-plus", "qwen3-coder-plus", "qwen-max"],
        ..LAB
    },
    ProviderSpec {
        id: "moonshot",
        label: "Moonshot AI",
        summary: "Kimi models with a long context window.",
        base_url: "https://api.moonshot.ai/v1",
        key_env: "MOONSHOT_API_KEY",
        key_url: "https://platform.moonshot.ai/console/api-keys",
        models: &["kimi-k2-0905-preview", "kimi-k2-turbo-preview", "kimi-k2-thinking"],
        ..LAB
    },
    ProviderSpec {
        id: "zai",
        label: "Z.ai",
        summary: "GLM models from Zhipu AI.",
        base_url: "https://api.z.ai/api/paas/v4",
        key_env: "ZAI_API_KEY",
        key_url: "https://z.ai/manage-apikey/apikey-list",
        models: &["glm-4.6", "glm-4.5-air"],
        ..LAB
    },
    ProviderSpec {
        id: "minimax",
        label: "MiniMax",
        summary: "MiniMax models for agents and code.",
        base_url: "https://api.minimax.io/v1",
        key_env: "MINIMAX_API_KEY",
        key_url: "https://platform.minimax.io",
        models: &["MiniMax-M2"],
        ..LAB
    },
    ProviderSpec {
        id: "mimo",
        label: "Xiaomi MiMo",
        summary: "MiMo models from Xiaomi.",
        base_url: "https://api.xiaomimimo.com/v1",
        key_env: "MIMO_API_KEY",
        models: &["mimo-v2.5-pro"],
        ..LAB
    },
];
