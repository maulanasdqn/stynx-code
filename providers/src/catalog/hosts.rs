use super::{Dialect, KeyPolicy, Protocol, ProviderKind, ProviderSpec};

const HOST: ProviderSpec = ProviderSpec {
    id: "",
    label: "",
    summary: "",
    kind: ProviderKind::Host,
    protocol: Protocol::OpenAiCompatible,
    base_url: "",
    base_url_hint: "",
    key_env: "",
    key_policy: KeyPolicy::Required,
    key_url: "",
    models: &[],
    dialect: Dialect::STANDARD,
};

const LOCAL_HOST: ProviderSpec = ProviderSpec { kind: ProviderKind::Local, key_policy: KeyPolicy::Unused, ..HOST };

pub(super) const HOSTS: &[ProviderSpec] = &[
    ProviderSpec {
        id: "openrouter",
        label: "OpenRouter",
        summary: "One key for hundreds of models from many labs.",
        base_url: "https://openrouter.ai/api/v1",
        key_env: "OPENROUTER_API_KEY",
        key_url: "https://openrouter.ai/keys",
        models: &["openrouter/auto", "anthropic/claude-sonnet-4.5", "openai/gpt-5", "google/gemini-2.5-pro", "qwen/qwen3-coder"],
        ..HOST
    },
    ProviderSpec {
        id: "vercel",
        label: "Vercel AI Gateway",
        summary: "One key for the models of many labs, with spend controls.",
        base_url: "https://ai-gateway.vercel.sh/v1",
        key_env: "AI_GATEWAY_API_KEY",
        key_url: "https://vercel.com/dashboard",
        models: &["anthropic/claude-sonnet-4.5", "openai/gpt-5", "xai/grok-code-fast-1"],
        ..HOST
    },
    ProviderSpec {
        id: "groq",
        label: "Groq",
        summary: "Very fast inference of open models.",
        base_url: "https://api.groq.com/openai/v1",
        key_env: "GROQ_API_KEY",
        key_url: "https://console.groq.com/keys",
        models: &["openai/gpt-oss-120b", "moonshotai/kimi-k2-instruct-0905", "qwen/qwen3-32b"],
        ..HOST
    },
    ProviderSpec {
        id: "cerebras",
        label: "Cerebras",
        summary: "Very fast inference of open models on wafer-scale chips.",
        base_url: "https://api.cerebras.ai/v1",
        key_env: "CEREBRAS_API_KEY",
        key_url: "https://cloud.cerebras.ai",
        models: &["gpt-oss-120b", "qwen-3-235b-a22b-instruct-2507"],
        ..HOST
    },
    ProviderSpec {
        id: "together",
        label: "Together AI",
        summary: "Open models such as Qwen, Kimi, DeepSeek, and Llama.",
        base_url: "https://api.together.xyz/v1",
        key_env: "TOGETHER_API_KEY",
        key_url: "https://api.together.ai/settings/api-keys",
        models: &["Qwen/Qwen3-Coder-480B-A35B-Instruct-FP8", "moonshotai/Kimi-K2-Instruct-0905", "deepseek-ai/DeepSeek-V3.1"],
        ..HOST
    },
    ProviderSpec {
        id: "fireworks",
        label: "Fireworks AI",
        summary: "Fast inference of open models.",
        base_url: "https://api.fireworks.ai/inference/v1",
        key_env: "FIREWORKS_API_KEY",
        key_url: "https://app.fireworks.ai/settings/users/api-keys",
        models: &[
            "accounts/fireworks/models/qwen3-coder-480b-a35b-instruct",
            "accounts/fireworks/models/kimi-k2-instruct-0905",
            "accounts/fireworks/models/deepseek-v3p1",
        ],
        ..HOST
    },
    ProviderSpec {
        id: "deepinfra",
        label: "DeepInfra",
        summary: "Low-cost inference of open models.",
        base_url: "https://api.deepinfra.com/v1/openai",
        key_env: "DEEPINFRA_API_KEY",
        key_url: "https://deepinfra.com/dash/api_keys",
        models: &["Qwen/Qwen3-Coder-480B-A35B-Instruct", "moonshotai/Kimi-K2-Instruct-0905", "deepseek-ai/DeepSeek-V3.1"],
        ..HOST
    },
    ProviderSpec {
        id: "huggingface",
        label: "Hugging Face",
        summary: "Open models through the Inference Providers router.",
        base_url: "https://router.huggingface.co/v1",
        key_env: "HF_TOKEN",
        key_url: "https://huggingface.co/settings/tokens",
        models: &["openai/gpt-oss-120b", "Qwen/Qwen3-Coder-480B-A35B-Instruct", "moonshotai/Kimi-K2-Instruct-0905"],
        ..HOST
    },
    ProviderSpec {
        id: "nvidia",
        label: "NVIDIA NIM",
        summary: "Open models on NVIDIA-hosted endpoints.",
        base_url: "https://integrate.api.nvidia.com/v1",
        key_env: "NVIDIA_API_KEY",
        key_url: "https://build.nvidia.com",
        models: &["openai/gpt-oss-120b", "qwen/qwen3-coder-480b-a35b-instruct", "moonshotai/kimi-k2-instruct"],
        ..HOST
    },
    ProviderSpec {
        id: "azure",
        label: "Azure OpenAI",
        summary: "OpenAI models on your Azure resource. The model is the name of your deployment.",
        base_url_hint: "https://<resource>.openai.azure.com/openai/v1",
        key_env: "AZURE_OPENAI_API_KEY",
        key_url: "https://portal.azure.com",
        models: &["gpt-5", "gpt-4.1"],
        dialect: Dialect::AZURE,
        ..HOST
    },
];

pub(super) const LOCAL: &[ProviderSpec] = &[
    ProviderSpec {
        id: "ollama",
        label: "Ollama",
        summary: "Models that run on this computer with Ollama. No API key.",
        base_url: "http://localhost:11434/v1",
        key_url: "https://ollama.com/download",
        models: &["qwen3-coder", "gpt-oss:20b", "llama3.1"],
        ..LOCAL_HOST
    },
    ProviderSpec {
        id: "lmstudio",
        label: "LM Studio",
        summary: "Models that run on this computer with LM Studio. No API key.",
        base_url: "http://localhost:1234/v1",
        key_url: "https://lmstudio.ai",
        models: &["qwen/qwen3-coder-30b", "openai/gpt-oss-20b"],
        ..LOCAL_HOST
    },
    ProviderSpec {
        id: super::CUSTOM_ID,
        label: "Custom endpoint",
        summary: "Any server with an OpenAI-compatible Chat Completions API, such as vLLM or llama.cpp.",
        base_url_hint: "https://llm.example.com/v1",
        key_env: "CUSTOM_API_KEY",
        key_policy: KeyPolicy::Optional,
        ..LOCAL_HOST
    },
];
