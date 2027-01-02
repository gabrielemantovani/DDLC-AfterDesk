# Models and API keys

The characters' replies are written by an AI model that you choose. Chess and the other board and arcade games need none.

## Which to pick

| You want | Use | Cost |
|---|---|---|
| To start quickly | OpenRouter, free models | Free: 20 requests a minute, 50 a day; 1000 a day once you have bought $10 of credit |
| A free backup for busy hours | Add a Groq key | Free tier with tight limits |
| Nothing to leave your PC | Ollama or LM Studio | Free, needs a capable PC |
| A paid model you already use | OpenAI | Per use |

Limits as published by [OpenRouter](https://openrouter.ai/docs/api/reference/limits) and [Groq](https://console.groq.com/docs/rate-limits) on 2 January 2027. They change.

## Free models, in the order the app asks them

This ranking is AfterDesk's own fallback order, not a quality test. The app asks the model you selected first; if it is busy, it goes down the list. All were listed by their service on 2 January 2027.

| # | Model | Service |
|---|---|---|
| 1 | `prime-intellect/intellect-4:free` (default) | OpenRouter |
| 2 | `~z-ai/glm-latest:free` | OpenRouter |
| 3 | `qwen/qwen3.8-27b`, with a Groq key | Groq |
| 4 | `google/gemma-4-31b-it:free` | OpenRouter |
| 5 | `recursive/flint-v1.1:free`, in private mode | OpenRouter |
| 6 | `openrouter/free`, which picks any free model | OpenRouter |

Other free chat models on OpenRouter that day, not ranked: `nvidia/nemotron-3-ultra-550b-a55b:free`, `nvidia/nemotron-3.5-super-vl:free`, `nvidia/nemotron-3.5-lightning:free`, `z-ai/glm-5.3:free`, `google/gemma-4-26b-a4b-it:free`, `particle-ai/particle-1:free`, `liquid/lfm-3-1.7b:free`. The [current list](https://openrouter.ai/models?max_price=0) is on OpenRouter.

## Add an API key

### OpenRouter

1. Make an account at [openrouter.ai](https://openrouter.ai/) and create a key on the [keys page](https://openrouter.ai/settings/keys).
2. Copy the key. It is shown once.
3. In AfterDesk, open **Settings > API > API Key**, paste it and press Enter. The first start also asks for it.

To change model, use **Settings > API > Model** and paste a name from the tables above.

### Groq backup

1. Create a key at [console.groq.com/keys](https://console.groq.com/keys).
2. Open **Settings > Character > Extras > Groq key** and paste it.

The backup is used only while a `:free` OpenRouter model is selected.

### OpenAI

Set **Settings > API > API Mode** to OpenAI, then enter the [key](https://platform.openai.com/api-keys) and model. Only that model is used.

### On your own PC

1. Install [Ollama](https://ollama.com) or [LM Studio](https://lmstudio.ai) and download a model in it.
2. Set **Settings > API > API Mode** to Custom.
3. Under **Endpoint**, enter `http://localhost:11434/v1/chat/completions` for Ollama, or `http://localhost:1234/v1/responses` for LM Studio.
4. Under **Model**, enter the model's name as that program shows it.

If you saved a key for another service, remove it first: in Custom mode it is sent to the address you enter.

## API documentation

[OpenRouter](https://openrouter.ai/docs/quickstart) · [Groq](https://console.groq.com/docs/quickstart) · [OpenAI](https://platform.openai.com/docs/api-reference) · [Ollama](https://docs.ollama.com/api) · [LM Studio](https://lmstudio.ai/docs/developer)
