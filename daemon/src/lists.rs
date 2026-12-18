use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub const DEFAULT_LISTS_DIR: &str = "/var/db/stealthtunnels/lists";
pub const GITHUB_LISTS_RAW_BASE: &str =
    "https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists";

#[derive(Clone, Copy, Debug)]
pub struct CategoryMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct ListMeta {
    pub id: &'static str,
    pub category: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub kind: &'static str,
    pub default_policy: &'static str,
    pub include: &'static [&'static str],
    pub builtin: &'static [&'static str],
}

pub const CATEGORIES: &[CategoryMeta] = &[
    CategoryMeta {
        id: "countries",
        name: "Major Countries (GeoIP)",
        description: "Collapsed IPv4 & IPv6 CIDR blocks for 32 major countries plus regional aggregates.",
    },
    CategoryMeta {
        id: "split-tunnel",
        name: "China & GFW Split-Tunnel",
        description: "Direct LAN/private, China IP/domain bypass lists, Apple China CDN, and GFW proxy domains.",
    },
    CategoryMeta {
        id: "ai",
        name: "AI & Developer Services",
        description: "OpenAI/ChatGPT, Anthropic/Claude, Google Gemini, Copilot, Cursor/Windsurf, Perplexity, xAI, and more.",
    },
    CategoryMeta {
        id: "streaming",
        name: "Streaming & Media",
        description: "Netflix, YouTube, Disney+, Spotify, TikTok, Twitch, BBC iPlayer, HBO Max, and Bilibili.",
    },
    CategoryMeta {
        id: "social-gaming",
        name: "Social, Messaging & Gaming",
        description: "Telegram (CIDRs + domains), Discord, WhatsApp, X/Twitter, Meta/Instagram, Reddit, Steam, and consoles.",
    },
    CategoryMeta {
        id: "adblock-privacy",
        name: "Ad-Blocking, Privacy & Malware",
        description: "Curated DNS blocklists (HaGeZi, OISD, AdGuard), malware/phishing feeds, and OS/app trackers.",
    },
    CategoryMeta {
        id: "cloud-dev",
        name: "Cloud & Tech Giants",
        description: "GitHub, Google, Apple, Microsoft, Cloudflare (CIDRs + domains), AWS, package registries, and VPS clouds.",
    },
    CategoryMeta {
        id: "regional-media",
        name: "Regional Streaming & Media",
        description: "Geo-locked regional streaming beyond raw country GeoIP (JP, UK, US, TW/HK, KR).",
    },
    CategoryMeta {
        id: "finance-shopping",
        name: "Finance, Crypto & Shopping",
        description: "Geo-fenced crypto exchanges and regional retail/payment platforms.",
    },
];

pub const FORMATS: &[(&str, &str, &str)] = &[
    ("plain", "txt", "Plain CIDR / Domain (OPNsense Alias)"),
    ("clash", "yaml", "Clash / Mihomo / Stash"),
    ("singbox", "json", "sing-box (Rule Set v2)"),
    ("surge", "list", "Surge"),
    ("qx", "list", "Quantumult X"),
    ("loon", "list", "Loon"),
    ("shadowrocket", "list", "Shadowrocket"),
    ("amnezia", "json", "AmneziaVPN Split-Tunnel"),
    ("wireguard", "txt", "WireGuard / AmneziaWG AllowedIPs"),
    ("xray", "json", "Xray / V2RayN / V2RayNG Routing Rule"),
];

pub const LISTS: &[ListMeta] = &[
    // --- Countries (32 + 2 aggregates) ---
    ListMeta { id: "cn", category: "countries", name: "China (CN)", description: "All China IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "DIRECT", include: &[], builtin: &[] },
    ListMeta { id: "us", category: "countries", name: "United States (US)", description: "All United States IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "hk", category: "countries", name: "Hong Kong (HK)", description: "All Hong Kong IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "tw", category: "countries", name: "Taiwan (TW)", description: "All Taiwan IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "jp", category: "countries", name: "Japan (JP)", description: "All Japan IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "sg", category: "countries", name: "Singapore (SG)", description: "All Singapore IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "kr", category: "countries", name: "South Korea (KR)", description: "All South Korea IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "gb", category: "countries", name: "United Kingdom (GB)", description: "All United Kingdom IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "de", category: "countries", name: "Germany (DE)", description: "All Germany IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "fr", category: "countries", name: "France (FR)", description: "All France IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "nl", category: "countries", name: "Netherlands (NL)", description: "All Netherlands IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "ca", category: "countries", name: "Canada (CA)", description: "All Canada IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "au", category: "countries", name: "Australia (AU)", description: "All Australia IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "nz", category: "countries", name: "New Zealand (NZ)", description: "All New Zealand IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "in", category: "countries", name: "India (IN)", description: "All India IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "ru", category: "countries", name: "Russia (RU)", description: "All Russia IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "ir", category: "countries", name: "Iran (IR)", description: "All Iran IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "br", category: "countries", name: "Brazil (BR)", description: "All Brazil IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "mx", category: "countries", name: "Mexico (MX)", description: "All Mexico IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "id", category: "countries", name: "Indonesia (ID)", description: "All Indonesia IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "vn", category: "countries", name: "Vietnam (VN)", description: "All Vietnam IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "th", category: "countries", name: "Thailand (TH)", description: "All Thailand IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "my", category: "countries", name: "Malaysia (MY)", description: "All Malaysia IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "ph", category: "countries", name: "Philippines (PH)", description: "All Philippines IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "ae", category: "countries", name: "United Arab Emirates (AE)", description: "All UAE IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "tr", category: "countries", name: "Turkey (TR)", description: "All Turkey IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "ch", category: "countries", name: "Switzerland (CH)", description: "All Switzerland IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "se", category: "countries", name: "Sweden (SE)", description: "All Sweden IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "pl", category: "countries", name: "Poland (PL)", description: "All Poland IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "ua", category: "countries", name: "Ukraine (UA)", description: "All Ukraine IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "za", category: "countries", name: "South Africa (ZA)", description: "All South Africa IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "it", category: "countries", name: "Italy (IT)", description: "All Italy IPv4 & IPv6 CIDR blocks.", kind: "cidr", default_policy: "PROXY", include: &[], builtin: &[] },
    ListMeta { id: "eu", category: "countries", name: "EU Core Aggregate", description: "Aggregated CIDRs for DE, FR, NL, IT, PL, and SE.", kind: "cidr", default_policy: "PROXY", include: &["de", "fr", "nl", "it", "pl", "se"], builtin: &[] },
    ListMeta { id: "asia-east", category: "countries", name: "East Asia Aggregate", description: "Aggregated CIDRs for JP, KR, TW, HK, and SG.", kind: "cidr", default_policy: "PROXY", include: &["jp", "kr", "tw", "hk", "sg"], builtin: &[] },

    // --- Split-Tunnel ---
    ListMeta {
        id: "lan-private",
        category: "split-tunnel",
        name: "LAN & Private Networks",
        description: "RFC1918, CGNAT, loopback, link-local, IPv6 ULA/link-local CIDRs and local domains.",
        kind: "mixed",
        default_policy: "DIRECT",
        include: &[],
        builtin: &[
            "0.0.0.0/8", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8",
            "169.254.0.0/16", "172.16.0.0/12", "192.0.0.0/24", "192.168.0.0/16",
            "198.18.0.0/15", "224.0.0.0/4", "240.0.0.0/4",
            "::1/128", "fc00::/7", "fe80::/10", "ff00::/8",
            "home.arpa", "lan", "local", "localhost",
        ],
    },
    ListMeta {
        id: "china-direct-ip",
        category: "split-tunnel",
        name: "China Direct IPs",
        description: "All China IPv4 & IPv6 CIDRs for direct bypass split-tunneling.",
        kind: "cidr",
        default_policy: "DIRECT",
        include: &["cn"],
        builtin: &[],
    },
    ListMeta {
        id: "china-direct-domains",
        category: "split-tunnel",
        name: "China Direct Domains",
        description: "Accelerated mainland China domains from dnsmasq-china-list.",
        kind: "domain",
        default_policy: "DIRECT",
        include: &[],
        builtin: &[
            "163.com", "alibaba.com", "alicdn.com", "alipay.com", "aliyun.com",
            "baidu.com", "bdstatic.com", "bilibili.com", "cn", "ctrip.com",
            "douban.com", "douyin.com", "jd.com", "meituan.com", "mi.com",
            "netease.com", "qq.com", "sina.com.cn", "sohu.com", "taobao.com",
            "tencent.com", "tmall.com", "weibo.com", "weixin.qq.com", "xiaomi.com",
            "zhihu.com",
        ],
    },
    ListMeta {
        id: "gfw-proxy-domains",
        category: "split-tunnel",
        name: "GFW Proxy Domains",
        description: "Commonly blocked domains via Loyalsoldier v2ray-rules-dat gfw.txt.",
        kind: "domain",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "bbc.co.uk", "discord.com", "facebook.com", "github.com", "google.com",
            "instagram.com", "medium.com", "netflix.com", "nytimes.com", "openai.com",
            "reddit.com", "spotify.com", "t.me", "telegram.org", "twitter.com",
            "whatsapp.com", "wikipedia.org", "x.com", "youtube.com",
        ],
    },
    ListMeta {
        id: "china-apple-direct",
        category: "split-tunnel",
        name: "Apple China CDN Direct",
        description: "Apple China-accelerated domains for direct local CDN speed.",
        kind: "domain",
        default_policy: "DIRECT",
        include: &[],
        builtin: &[
            "aaplimg.com", "apple.com.cn", "cdn-apple.com", "icloud.com.cn", "mzstatic.com",
        ],
    },

    // --- AI ---
    ListMeta {
        id: "ai-all",
        category: "ai",
        name: "All AI Services",
        description: "Combined rule list for OpenAI, Anthropic, Google AI, Copilot, Cursor/Codeium, Perplexity, xAI, and AI media hubs.",
        kind: "mixed",
        default_policy: "PROXY",
        include: &["openai", "anthropic", "google-ai", "github-copilot", "cursor-codeium", "perplexity-xai", "ai-media-hubs"],
        builtin: &[],
    },
    ListMeta {
        id: "openai",
        category: "ai",
        name: "OpenAI / ChatGPT",
        description: "OpenAI, ChatGPT, Sora, API, CDN domains, and official OpenAI IP JSON ranges.",
        kind: "mixed",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "ai.com", "chat.com", "chatgpt.com", "oaistatic.com", "oaiusercontent.com",
            "openai.com", "openaiapi-site.azureedge.net", "openaicom.imgix.net", "sora.com",
        ],
    },
    ListMeta {
        id: "anthropic",
        category: "ai",
        name: "Anthropic / Claude",
        description: "Anthropic, Claude.ai, Claude API, asset domains, and official Anthropic CIDRs.",
        kind: "mixed",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "160.79.104.0/21", "2607:6bc0::/48",
            "anthropic.com", "claude.ai", "claude.com", "claudeusercontent.com",
        ],
    },
    ListMeta {
        id: "deepseek-cn-ai",
        category: "ai",
        name: "DeepSeek & China AI",
        description: "DeepSeek, Qwen/DashScope, Kimi/Moonshot, Zhipu/GLM, Ernie, and Doubao domains (default DIRECT).",
        kind: "domain",
        default_policy: "DIRECT",
        include: &[],
        builtin: &[
            "bigmodel.cn", "chatglm.cn", "dashscope.aliyuncs.com", "deepseek.com",
            "doubao.com", "kimi.ai", "moonshot.cn", "qianwen.com", "qwen.ai",
            "siliconflow.cn", "yiyan.baidu.com", "zhipuai.cn",
        ],
    },
    ListMeta {
        id: "ai-media-hubs",
        category: "ai",
        name: "AI Media & Inference Hubs",
        description: "Midjourney, Runway, ElevenLabs, Suno, HuggingFace, Replicate, Groq, Together, OpenRouter, Stability AI.",
        kind: "domain",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "civitai.com", "elevenlabs.io", "fal.ai", "fireworks.ai", "groq.com",
            "hf.co", "hf.space", "huggingface.co", "klingai.com", "luma.ai",
            "midjourney.com", "openrouter.ai", "replicate.com", "runwayml.com",
            "stability.ai", "suno.ai", "suno.com", "together.ai", "together.xyz",
        ],
    },
    ListMeta {
        id: "google-ai",
        category: "ai",
        name: "Google Gemini & AI",
        description: "Gemini, AI Studio, DeepMind, NotebookLM, Bard, and Google Labs.",
        kind: "domain",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "ai.google.dev", "aistudio.google.com", "bard.google.com", "deepmind.com",
            "deepmind.google", "gemini.google.com", "generativeai.google",
            "generativelanguage.googleapis.com", "jules.google.com", "labs.google",
            "makersuite.google.com", "notebooklm.google", "notebooklm.google.com",
            "proactivebackend-pa.googleapis.com",
        ],
    },
    ListMeta {
        id: "github-copilot",
        category: "ai",
        name: "GitHub Copilot",
        description: "GitHub Copilot API, proxy, and telemetry endpoints.",
        kind: "domain",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "api.githubcopilot.com", "copilot-proxy.githubusercontent.com",
            "copilot-telemetry.githubusercontent.com", "copilot.github.com",
            "githubcopilot.com", "origin-tracker.githubusercontent.com",
        ],
    },
    ListMeta {
        id: "cursor-codeium",
        category: "ai",
        name: "Cursor, Windsurf & AI IDEs",
        description: "Cursor, Codeium/Windsurf, Devin/Cognition, Augment, and Tabnine.",
        kind: "domain",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "anysphere.co", "augmentcode.com", "codeium.com", "cognition.ai",
            "cursor-cdn.com", "cursor.com", "cursor.sh", "cursorapi.com",
            "devin.ai", "tabnine.com", "windsurf.com",
        ],
    },
    ListMeta {
        id: "perplexity-xai",
        category: "ai",
        name: "Perplexity, xAI & More AI",
        description: "Perplexity, xAI/Grok, Mistral, Cohere, Meta AI, Midjourney, HuggingFace, Groq, Together, Replicate, ElevenLabs, Suno, Runway, Poe, Character.AI, DeepSeek.",
        kind: "domain",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "character.ai", "cohere.ai", "cohere.com", "deepseek.com", "elevenlabs.io",
            "grok.com", "groq.com", "hf.co", "hf.space", "huggingface.co", "meta.ai",
            "midjourney.com", "mistral.ai", "openrouter.ai", "perplexity.ai", "poe.com",
            "pplx.ai", "replicate.com", "runwayml.com", "suno.ai", "suno.com",
            "together.ai", "together.xyz", "x.ai",
        ],
    },

    // --- Streaming ---
    ListMeta {
        id: "streaming-all",
        category: "streaming",
        name: "All International Streaming",
        description: "Combined list for Netflix, YouTube, Disney+, Spotify, TikTok, Twitch, BBC iPlayer, and HBO Max.",
        kind: "domain",
        default_policy: "PROXY",
        include: &["netflix", "youtube", "disney-plus", "spotify", "tiktok", "twitch", "bbc-iplayer", "hbo-max"],
        builtin: &[],
    },
    ListMeta { id: "netflix", category: "streaming", name: "Netflix", description: "Netflix streaming, API, and Fast.com domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["fast.com", "netflix.com", "netflix.net", "nflxext.com", "nflximg.com", "nflximg.net", "nflxso.net", "nflxvideo.net"] },
    ListMeta { id: "youtube", category: "streaming", name: "YouTube", description: "YouTube video, CDN, short links, and static asset domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["ggpht.com", "googlevideo.com", "youtu.be", "youtube-nocookie.com", "youtube.com", "youtubei.googleapis.com", "ytimg.com"] },
    ListMeta { id: "disney-plus", category: "streaming", name: "Disney+", description: "Disney+, BAMGrid, and Disney streaming CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["bamgrid.com", "disney-plus.net", "disneyplus.com", "dssott.com", "starott.com"] },
    ListMeta { id: "spotify", category: "streaming", name: "Spotify", description: "Spotify streaming, CDN, and shortlink domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["pscdn.co", "scdn.co", "spoti.fi", "spotify.com", "spotifycdn.com", "spotifycdn.net"] },
    ListMeta { id: "tiktok", category: "streaming", name: "TikTok", description: "TikTok international video and CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["byteoversea.com", "ibytedtos.com", "muscdn.com", "musical.ly", "tik-tokapi.com", "tiktok.com", "tiktokcdn.com", "tiktokv.com"] },
    ListMeta { id: "twitch", category: "streaming", name: "Twitch", description: "Twitch live video, JTV, and CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["ext-twitch.tv", "jtvnw.net", "ttvnw.net", "twitch.tv", "twitchcdn.net"] },
    ListMeta { id: "bbc-iplayer", category: "streaming", name: "BBC iPlayer", description: "BBC and BBC iPlayer UK streaming domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["bbc.co.uk", "bbc.com", "bbci.co.uk", "bbctvapps.co.uk", "iplayer.bbc.co.uk"] },
    ListMeta { id: "hbo-max", category: "streaming", name: "Max / HBO Max", description: "Max and HBO Max streaming domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["hbo.com", "hbomax.com", "hbomaxcdn.com", "max.com", "warnermediacdn.com"] },
    ListMeta { id: "bilibili", category: "streaming", name: "Bilibili (Direct)", description: "Bilibili video and CDN domains (default DIRECT).", kind: "domain", default_policy: "DIRECT", include: &[], builtin: &["acgvideo.com", "b23.tv", "biliapi.com", "biliapi.net", "bilibili.com", "bilibili.tv", "bilivideo.cn", "bilivideo.com", "hdslb.com"] },

    // --- Social & Gaming ---
    ListMeta {
        id: "telegram",
        category: "social-gaming",
        name: "Telegram",
        description: "Official Telegram IPv4/IPv6 CIDR blocks and domains.",
        kind: "mixed",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "91.105.192.0/23", "91.108.4.0/22", "91.108.8.0/22", "91.108.12.0/22",
            "91.108.16.0/22", "91.108.20.0/22", "91.108.56.0/22", "149.154.160.0/20",
            "185.76.151.0/24",
            "2001:67c:4e8::/48", "2001:b28:f23c::/48", "2001:b28:f23d::/48",
            "2001:b28:f23f::/48", "2a0a:f280::/32",
            "t.me", "tdesktop.com", "telegra.ph", "telegram.me", "telegram.org", "telesco.pe",
        ],
    },
    ListMeta { id: "discord", category: "social-gaming", name: "Discord", description: "Discord messaging, voice, and media CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["dis.gd", "discord.co", "discord.com", "discord.gg", "discord.media", "discordapp.com", "discordapp.net", "discordcdn.com", "discordstatus.com"] },
    ListMeta { id: "whatsapp", category: "social-gaming", name: "WhatsApp", description: "WhatsApp messaging, calling, and CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["wa.me", "whatsapp.com", "whatsapp.net"] },
    ListMeta { id: "x-twitter", category: "social-gaming", name: "X / Twitter", description: "X (Twitter), shortlinks, and media CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["periscope.tv", "pscp.tv", "t.co", "twimg.com", "twitter.com", "x.com"] },
    ListMeta { id: "meta-instagram", category: "social-gaming", name: "Meta / Instagram / Facebook", description: "Facebook, Instagram, Threads, and Meta CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["cdninstagram.com", "facebook.com", "facebook.net", "fb.com", "fb.me", "fbcdn.net", "fbsbx.com", "instagram.com", "messenger.com", "meta.com", "threads.net"] },
    ListMeta { id: "reddit", category: "social-gaming", name: "Reddit", description: "Reddit web, API, and media CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["redd.it", "reddit.com", "redditmedia.com", "redditstatic.com"] },
    ListMeta { id: "steam", category: "social-gaming", name: "Steam", description: "Steam store, community, and download CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["steam-chat.com", "steamcommunity.com", "steamcontent.com", "steamgames.com", "steampowered.com", "steamstatic.com", "steamusercontent.com"] },
    ListMeta { id: "gaming-consoles", category: "social-gaming", name: "Gaming Consoles & Riot/Epic", description: "PlayStation, Xbox, Nintendo, Riot Games, and Epic Games domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["epicgames.com", "leagueoflegends.com", "nintendo.com", "nintendo.net", "playstation.com", "playstation.net", "riotcdn.net", "riotgames.com", "sonyentertainmentnetwork.com", "unrealengine.com", "valorant.com", "xbox.com", "xboxlive.com"] },

    // --- Adblock & Privacy ---
    ListMeta { id: "ads-hagezi-light", category: "adblock-privacy", name: "HaGeZi Light Adblock", description: "Lightweight DNS ad/tracker blocklist from HaGeZi.", kind: "domain", default_policy: "REJECT", include: &[], builtin: &["2mdn.net", "adnxs.com", "adservice.google.com", "advertising.com", "criteo.com", "doubleclick.net", "googleadservices.com", "googlesyndication.com", "moatads.com", "outbrain.com", "pubmatic.com", "rubiconproject.com", "taboola.com"] },
    ListMeta { id: "ads-oisd-small", category: "adblock-privacy", name: "OISD Small Blocklist", description: "Compact low-false-positive ad & tracker blocklist from OISD.", kind: "domain", default_policy: "REJECT", include: &[], builtin: &["adcolony.com", "admob.com", "adsrvr.org", "applovin.com", "chartboost.com", "doubleclick.net", "inmobi.com", "ironsrc.com", "mopub.com", "unityads.unity3d.com", "vungle.com"] },
    ListMeta { id: "ads-adguard", category: "adblock-privacy", name: "AdGuard / Reject List", description: "Comprehensive reject domains from Loyalsoldier v2ray-rules-dat.", kind: "domain", default_policy: "REJECT", include: &[], builtin: &["ad.doubleclick.net", "ads.google.com", "ads.yahoo.com", "analytics.google.com", "doubleclick.net", "google-analytics.com", "googlesyndication.com", "googletagmanager.com", "pagead2.googlesyndication.com"] },
    ListMeta { id: "malware-phishing", category: "adblock-privacy", name: "Malware & Phishing (HaGeZi TIF Mini)", description: "Threat Intelligence Feeds mini list for malware, phishing, and C2 domains.", kind: "domain", default_policy: "REJECT", include: &[], builtin: &[] },
    ListMeta { id: "trackers-telemetry", category: "adblock-privacy", name: "OS & App Trackers / Telemetry", description: "Common OS, mobile, and analytics telemetry domains.", kind: "domain", default_policy: "REJECT", include: &[], builtin: &["adjust.com", "amplitude.com", "app-measurement.com", "appsflyer.com", "branch.io", "braze.com", "bugsnag.com", "crashlytics.com", "events.data.microsoft.com", "firebase-settings.crashlytics.com", "hotjar.com", "metrics.icloud.com", "mixpanel.com", "onesignal.com", "scorecardresearch.com", "segment.io", "sentry.io", "telemetry.microsoft.com", "vortex.data.microsoft.com"] },

    // --- Cloud & Dev ---
    ListMeta { id: "github", category: "cloud-dev", name: "GitHub", description: "GitHub web, API, git, assets, and container registry domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["ghcr.io", "github.blog", "github.com", "github.io", "githubapp.com", "githubassets.com", "githubusercontent.com", "githubstatus.com"] },
    ListMeta { id: "google", category: "cloud-dev", name: "Google Services", description: "Google search, APIs, cloud, static assets, and Gmail domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["1e100.net", "gmail.com", "goo.gl", "google.com", "googleapis.com", "googlecode.com", "googleusercontent.com", "googlevideo.com", "gstatic.com", "withgoogle.com"] },
    ListMeta { id: "apple", category: "cloud-dev", name: "Apple Services", description: "Apple, iCloud, App Store, and CDN domains.", kind: "domain", default_policy: "DIRECT", include: &[], builtin: &["aaplimg.com", "apple-cloudkit.com", "apple-dns.net", "apple.com", "apple.news", "cdn-apple.com", "icloud-content.com", "icloud.com", "itunes.apple.com", "me.com", "mzstatic.com"] },
    ListMeta { id: "microsoft", category: "cloud-dev", name: "Microsoft & Azure", description: "Microsoft, Office 365, OneDrive, Live, and Azure domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["azure.com", "azureedge.net", "live.com", "microsoft.com", "microsoftonline.com", "msn.com", "office.com", "office.net", "onedrive.com", "outlook.com", "sharepoint.com", "windows.com", "windowsupdate.com"] },
    ListMeta {
        id: "cloudflare",
        category: "cloud-dev",
        name: "Cloudflare",
        description: "Official Cloudflare IPv4/IPv6 CIDR blocks and domains.",
        kind: "mixed",
        default_policy: "PROXY",
        include: &[],
        builtin: &[
            "1.1.1.1/32", "1.0.0.1/32", "103.21.244.0/22", "103.22.200.0/22", "103.31.4.0/22",
            "104.16.0.0/13", "104.24.0.0/14", "108.162.192.0/18", "131.0.72.0/22",
            "141.101.64.0/18", "162.158.0.0/15", "172.64.0.0/13", "173.245.48.0/20",
            "188.114.96.0/20", "190.93.240.0/20", "197.234.240.0/22", "198.41.128.0/17",
            "2400:cb00::/32", "2405:8100::/32", "2405:b500::/32", "2606:4700::/32",
            "2803:f800::/32", "2a06:98c0::/29", "2c0f:f248::/32",
            "cloudflare-dns.com", "cloudflare.com", "cloudflareclient.com",
            "cloudflareinsights.com", "workers.dev",
        ],
    },
    ListMeta { id: "aws", category: "cloud-dev", name: "Amazon Web Services (AWS)", description: "AWS console, CloudFront, S3, and Amazon domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["amazon.com", "amazonaws.com", "aws.amazon.com", "awsstatic.com", "cloudfront.net"] },
    ListMeta { id: "package-registries", category: "cloud-dev", name: "Developer Package Registries", description: "Docker Hub, GHCR, npm, PyPI, crates.io, Go proxy, RubyGems, and Maven Central.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["crates.io", "docker.com", "docker.io", "ghcr.io", "npmjs.com", "npmjs.org", "proxy.golang.org", "pypi.org", "pythonhosted.org", "quay.io", "repo.maven.apache.org", "rubygems.org", "static.crates.io"] },
    ListMeta { id: "vps-clouds", category: "cloud-dev", name: "VPS & Cloud Providers", description: "Hetzner, DigitalOcean, Vultr, Linode/Akamai, and Oracle Cloud domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["digitalocean.com", "hetzner.cloud", "hetzner.com", "linode.com", "oraclecloud.com", "vultr.com"] },

    // --- Social & Gaming additions ---
    ListMeta { id: "line-kakao", category: "social-gaming", name: "LINE & Kakao", description: "LINE (JP/TW/TH) and KakaoTalk (KR) messaging and CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["kakao.com", "kakaocdn.net", "line-apps.com", "line-scdn.net", "line.me", "naver.jp"] },
    ListMeta { id: "signal", category: "social-gaming", name: "Signal Messenger", description: "Signal encrypted messaging, voice, and CDN domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["signal.art", "signal.org", "whispersystems.org"] },
    ListMeta { id: "vr-meta-quest", category: "social-gaming", name: "Meta Quest / VR", description: "Meta Quest / Oculus store, firmware updates, and VR telemetry domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["meta.com", "oculus.com", "oculuscdn.com", "oculusrift.com"] },

    // --- Regional Streaming & Media ---
    ListMeta { id: "jp-media", category: "regional-media", name: "Japan Streaming & Media", description: "Abema, DMM, Niconico, TVer, U-NEXT, Radiko, Pixiv, NHK Plus, and Crunchyroll JP.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["abema.io", "abema.tv", "ameba.jp", "dmm.co.jp", "dmm.com", "nhk.or.jp", "nicovideo.jp", "nimg.jp", "pixiv.net", "pximg.net", "radiko.jp", "tver.jp", "unext.jp", "video.unext.jp"] },
    ListMeta { id: "uk-media", category: "regional-media", name: "UK Streaming & Media", description: "BBC iPlayer, ITVX, Channel 4, Sky Go, and NowTV UK domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["bbc.co.uk", "bbc.com", "bbci.co.uk", "channel4.com", "itv.com", "itvstatic.com", "nowtv.com", "sky.com"] },
    ListMeta { id: "us-media", category: "regional-media", name: "US Streaming & Media", description: "Hulu, Peacock, Paramount+, ESPN+, Crunchyroll, and Sling TV.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["crunchyroll.com", "espn.com", "hulu.com", "huluim.com", "paramountplus.com", "peacocktv.com", "sling.com", "vrv.co"] },
    ListMeta { id: "tw-hk-media", category: "regional-media", name: "Taiwan & Hong Kong Media", description: "Bahamut Anime, Viu, ViuTV, myTV SUPER, and KKTV.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["bahamut.com.tw", "gamer.com.tw", "kktv.me", "mytvsuper.com", "viu.com", "viu.tv"] },
    ListMeta { id: "kr-media", category: "regional-media", name: "South Korea Streaming & Media", description: "TVING, Wavve, Coupang Play, Watcha, and AfreecaTV/SOOP.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["afreecatv.com", "coupangplay.com", "sooplive.co.kr", "tving.com", "watcha.com", "wavve.com"] },

    // --- Finance, Crypto & Shopping ---
    ListMeta { id: "crypto-exchanges", category: "finance-shopping", name: "Crypto Exchanges", description: "Geo-fenced cryptocurrency exchanges (Binance, Coinbase, Kraken, Bybit, OKX, Bitget).", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["binance.com", "bitget.com", "bybit.com", "coinbase.com", "crypto.com", "gate.io", "kraken.com", "kucoin.com", "okx.com"] },
    ListMeta { id: "jp-shopping", category: "finance-shopping", name: "Japan Retail & Payments", description: "Rakuten, Mercari, Yahoo! Japan, PayPay, and Amazon.co.jp domains.", kind: "domain", default_policy: "PROXY", include: &[], builtin: &["amazon.co.jp", "mercari.com", "mercari.jp", "paypay.ne.jp", "rakuten.co.jp", "yahoo.co.jp", "yimg.jp"] },
];

pub fn is_valid_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn find_meta(category: &str, id: &str) -> Option<&'static ListMeta> {
    if !is_valid_slug(category) || !is_valid_slug(id) {
        return None;
    }
    LISTS.iter().find(|m| m.category == category && m.id == id)
}

pub fn find_meta_by_id(id: &str) -> Option<&'static ListMeta> {
    LISTS.iter().find(|m| m.id == id)
}

pub fn normalize_format(raw: &str) -> Result<(&'static str, &'static str), String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "plain" | "cidr" | "opnsense" | "txt" => Ok(("plain", "txt")),
        "clash" | "mihomo" | "stash" | "yaml" => Ok(("clash", "yaml")),
        "singbox" | "sing-box" | "sfa" | "sfi" => Ok(("singbox", "json")),
        "surge" => Ok(("surge", "list")),
        "qx" | "quantumultx" => Ok(("qx", "list")),
        "loon" => Ok(("loon", "list")),
        "shadowrocket" | "sr" => Ok(("shadowrocket", "list")),
        "amnezia" => Ok(("amnezia", "json")),
        "wireguard" | "awg" | "wg" => Ok(("wireguard", "txt")),
        "xray" | "v2ray" | "v2rayn" | "v2rayng" => Ok(("xray", "json")),
        other => Err(format!("Unsupported format: {}", other)),
    }
}

pub fn github_fallback_url(category: &str, id: &str, fmt: &str) -> Result<String, String> {
    if !is_valid_slug(category) || !is_valid_slug(id) {
        return Err("Invalid category or list id".to_string());
    }
    let (norm_fmt, ext) = normalize_format(fmt)?;
    Ok(format!(
        "{}/{}/{}/{}.{}",
        GITHUB_LISTS_RAW_BASE, norm_fmt, category, id, ext
    ))
}

fn read_local_canonical(lists_dir: &str, category: &str, id: &str) -> Option<Vec<String>> {
    if !is_valid_slug(category) || !is_valid_slug(id) {
        return None;
    }
    let path = Path::new(lists_dir).join(category).join(format!("{}.txt", id));
    let content = fs::read_to_string(path).ok()?;
    let lines: Vec<String> = content
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.to_string())
        .collect();
    if lines.is_empty() {
        None
    } else {
        Some(lines)
    }
}

pub fn resolve_list_entries(
    lists_dir: &str,
    category: &str,
    id: &str,
) -> Option<(&'static ListMeta, Vec<String>)> {
    let meta = find_meta(category, id)?;
    if let Some(local) = read_local_canonical(lists_dir, category, id) {
        return Some((meta, local));
    }

    let mut set = BTreeSet::new();
    for item in meta.builtin {
        set.insert((*item).to_string());
    }
    for inc_id in meta.include {
        if let Some(inc) = find_meta_by_id(inc_id) {
            if let Some(local) = read_local_canonical(lists_dir, inc.category, inc.id) {
                for l in local {
                    set.insert(l);
                }
            } else {
                for item in inc.builtin {
                    set.insert((*item).to_string());
                }
            }
        }
    }
    Some((meta, set.into_iter().collect()))
}

pub fn split_domain_entry(entry: &str) -> (&'static str, &str) {
    if let Some(rest) = entry.strip_prefix("full:") {
        ("full", rest.trim())
    } else if let Some(rest) = entry.strip_prefix("keyword:") {
        ("keyword", rest.trim())
    } else if let Some(rest) = entry.strip_prefix("regexp:") {
        ("regexp", rest.trim())
    } else if let Some(rest) = entry.strip_prefix("domain:") {
        ("domain", rest.trim())
    } else {
        ("domain", entry.trim())
    }
}

pub fn split_entries_by_type(entries: &[String]) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut v4 = Vec::new();
    let mut v6 = Vec::new();
    let mut domains = Vec::new();
    for e in entries {
        let t = e.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with("full:") || t.starts_with("keyword:") || t.starts_with("regexp:") || t.starts_with("domain:") {
            domains.push(t.to_string());
        } else if is_ipv6_cidr(t) {
            v6.push(t.to_string());
        } else if is_cidr(t) {
            v4.push(t.to_string());
        } else {
            domains.push(t.to_string());
        }
    }
    (v4, v6, domains)
}

pub fn parse_inline_entries(raw: &str) -> Vec<String> {
    raw.split(['\n', '\r', ','])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .map(|s| s.to_string())
        .collect()
}

pub fn resolve_list_entries_ext(
    cfg: &crate::config::PluginConfig,
    lists_dir: &str,
    list_ref: &str,
) -> Vec<String> {
    let trimmed = list_ref.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Some(tag) = trimmed.strip_prefix("custom/") {
        if !is_valid_slug(tag) {
            return Vec::new();
        }
        let mut set = BTreeSet::new();
        if let Some(local) = read_local_canonical(lists_dir, "custom", tag) {
            for e in local {
                set.insert(e);
            }
        }
        let mut excludes = BTreeSet::new();
        if let Some(rl) = cfg.routing_lists.values().find(|l| l.tag == tag && l.enabled) {
            for e in parse_inline_entries(&rl.inline_entries) {
                set.insert(e);
            }
            for ex in parse_inline_entries(&rl.exclude_entries) {
                excludes.insert(ex.to_ascii_lowercase());
            }
        }
        if !excludes.is_empty() {
            set.retain(|e| !excludes.contains(&e.to_ascii_lowercase()));
        }
        return set.into_iter().collect();
    }
    if let Some((cat, id)) = trimmed.split_once('/') {
        return resolve_list_entries(lists_dir, cat, id)
            .map(|(_, e)| e)
            .unwrap_or_default();
    }
    if let Some(meta) = find_meta_by_id(trimmed) {
        return resolve_list_entries(lists_dir, meta.category, meta.id)
            .map(|(_, e)| e)
            .unwrap_or_default();
    }
    Vec::new()
}

pub fn is_cidr(entry: &str) -> bool {
    !entry.starts_with("full:")
        && !entry.starts_with("keyword:")
        && !entry.starts_with("regexp:")
        && !entry.starts_with("domain:")
        && (entry.contains('/') || entry.contains(':') || entry.parse::<std::net::IpAddr>().is_ok())
}

pub fn is_ipv6_cidr(entry: &str) -> bool {
    !entry.starts_with("full:")
        && !entry.starts_with("keyword:")
        && !entry.starts_with("regexp:")
        && !entry.starts_with("domain:")
        && (entry.contains(':') || matches!(entry.parse::<std::net::IpAddr>(), Ok(std::net::IpAddr::V6(_))))
}

fn sanitize_policy(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

/// Returns `(content_type, filename, body)`.
pub fn format_entries(
    meta: &ListMeta,
    entries: &[String],
    fmt: &str,
    policy_override: Option<&str>,
) -> Result<(String, String, String), String> {
    let (norm_fmt, ext) = normalize_format(fmt)?;
    let filename = format!("{}-{}.{}", meta.category, meta.id, ext);
    let policy = policy_override
        .map(|p| sanitize_policy(p, meta.default_policy))
        .unwrap_or_else(|| meta.default_policy.to_string());

    let mut v4: Vec<&str> = Vec::new();
    let mut v6: Vec<&str> = Vec::new();
    let mut domains: Vec<&str> = Vec::new();
    for e in entries {
        if is_ipv6_cidr(e) {
            v6.push(e.as_str());
        } else if is_cidr(e) {
            v4.push(e.as_str());
        } else {
            domains.push(e.as_str());
        }
    }

    let hdr = format!(
        "# {} ({}/{})\n# Format: {} | Entries: {}\n# Generated by opnsense-os-stealth-tunnels\n",
        meta.name,
        meta.category,
        meta.id,
        norm_fmt,
        entries.len()
    );

    let (ctype, body) = match norm_fmt {
        "plain" => {
            let mut out = hdr;
            for item in v4.iter().chain(v6.iter()).chain(domains.iter()) {
                out.push_str(item);
                out.push('\n');
            }
            ("text/plain; charset=utf-8", out)
        }
        "clash" => {
            let mut out = hdr;
            out.push_str("payload:\n");
            for c in &v4 {
                out.push_str(&format!("  - 'IP-CIDR,{},no-resolve'\n", c));
            }
            for c in &v6 {
                out.push_str(&format!("  - 'IP-CIDR6,{},no-resolve'\n", c));
            }
            for d in &domains {
                let (kind, val) = split_domain_entry(d);
                let prefix = match kind {
                    "full" => "DOMAIN",
                    "keyword" => "DOMAIN-KEYWORD",
                    _ => "DOMAIN-SUFFIX",
                };
                out.push_str(&format!("  - '{},{}'\n", prefix, val));
            }
            ("text/yaml; charset=utf-8", out)
        }
        "singbox" => {
            let mut rule = serde_json::Map::new();
            let mut d_suffix = Vec::new();
            let mut d_full = Vec::new();
            let mut d_kw = Vec::new();
            let mut d_rx = Vec::new();
            for d in &domains {
                match split_domain_entry(d) {
                    ("full", v) => d_full.push(v),
                    ("keyword", v) => d_kw.push(v),
                    ("regexp", v) => d_rx.push(v),
                    (_, v) => d_suffix.push(v),
                }
            }
            if !d_full.is_empty() {
                rule.insert("domain".into(), json!(d_full));
            }
            if !d_suffix.is_empty() {
                rule.insert("domain_suffix".into(), json!(d_suffix));
            }
            if !d_kw.is_empty() {
                rule.insert("domain_keyword".into(), json!(d_kw));
            }
            if !d_rx.is_empty() {
                rule.insert("domain_regex".into(), json!(d_rx));
            }
            let mut ips: Vec<&str> = Vec::with_capacity(v4.len() + v6.len());
            ips.extend_from_slice(&v4);
            ips.extend_from_slice(&v6);
            if !ips.is_empty() {
                rule.insert("ip_cidr".into(), json!(ips));
            }
            let rules = if rule.is_empty() {
                json!([])
            } else {
                json!([Value::Object(rule)])
            };
            let doc = json!({ "version": 2, "rules": rules });
            (
                "application/json; charset=utf-8",
                format!("{}\n", serde_json::to_string_pretty(&doc).unwrap_or_default()),
            )
        }
        "surge" | "loon" | "shadowrocket" => {
            let mut out = hdr;
            for c in &v4 {
                out.push_str(&format!("IP-CIDR,{},no-resolve\n", c));
            }
            for c in &v6 {
                out.push_str(&format!("IP-CIDR6,{},no-resolve\n", c));
            }
            for d in &domains {
                let (kind, val) = split_domain_entry(d);
                let prefix = match kind {
                    "full" => "DOMAIN",
                    "keyword" => "DOMAIN-KEYWORD",
                    _ => "DOMAIN-SUFFIX",
                };
                out.push_str(&format!("{},{}\n", prefix, val));
            }
            ("text/plain; charset=utf-8", out)
        }
        "qx" => {
            let mut out = hdr;
            for c in &v4 {
                out.push_str(&format!("IP-CIDR,{},{}\n", c, policy));
            }
            for c in &v6 {
                out.push_str(&format!("IP6-CIDR,{},{}\n", c, policy));
            }
            for d in &domains {
                let (kind, val) = split_domain_entry(d);
                let prefix = match kind {
                    "full" => "HOST",
                    "keyword" => "HOST-KEYWORD",
                    _ => "HOST-SUFFIX",
                };
                out.push_str(&format!("{},{},{}\n", prefix, val, policy));
            }
            ("text/plain; charset=utf-8", out)
        }
        "amnezia" => {
            let mut arr: Vec<Value> = Vec::with_capacity(entries.len());
            for c in v4.iter().chain(v6.iter()) {
                arr.push(json!({ "hostname": c, "ip": c }));
            }
            for d in &domains {
                arr.push(json!({ "hostname": d, "ip": "" }));
            }
            (
                "application/json; charset=utf-8",
                format!("{}\n", serde_json::to_string_pretty(&arr).unwrap_or_default()),
            )
        }
        "wireguard" => {
            let mut out = hdr;
            let mut ips: Vec<&str> = Vec::with_capacity(v4.len() + v6.len());
            ips.extend_from_slice(&v4);
            ips.extend_from_slice(&v6);
            if ips.is_empty() {
                out.push_str("# No IP/CIDR entries in this domain-only list; use clash/singbox/surge/etc.\n");
            } else {
                out.push_str(&format!("AllowedIPs = {}\n", ips.join(", ")));
            }
            ("text/plain; charset=utf-8", out)
        }
        "xray" => {
            let outbound = match policy.as_str() {
                "DIRECT" => "direct",
                "REJECT" => "block",
                _ => "proxy",
            };
            let ds: Vec<String> = domains
                .iter()
                .map(|d| {
                    let (kind, val) = split_domain_entry(d);
                    format!("{}:{}", kind, val)
                })
                .collect();
            let mut ips: Vec<&str> = Vec::with_capacity(v4.len() + v6.len());
            ips.extend_from_slice(&v4);
            ips.extend_from_slice(&v6);
            // Xray evaluates domain+ip in a single rule as AND; emit an array of 2 rules for OR semantics.
            let doc = if !ds.is_empty() && !ips.is_empty() {
                json!([
                    { "type": "field", "domain": ds, "outboundTag": outbound },
                    { "type": "field", "ip": ips, "outboundTag": outbound }
                ])
            } else {
                let mut rule = serde_json::Map::new();
                rule.insert("type".into(), json!("field"));
                if !ds.is_empty() {
                    rule.insert("domain".into(), json!(ds));
                }
                if !ips.is_empty() {
                    rule.insert("ip".into(), json!(ips));
                }
                rule.insert("outboundTag".into(), json!(outbound));
                Value::Object(rule)
            };
            (
                "application/json; charset=utf-8",
                format!(
                    "{}\n",
                    serde_json::to_string_pretty(&doc).unwrap_or_default()
                ),
            )
        }
        _ => return Err(format!("Unsupported format: {}", norm_fmt)),
    };

    Ok((ctype.to_string(), filename, body))
}

#[allow(dead_code)]
pub fn catalog_json(lists_dir: &str) -> Value {
    catalog_json_with_custom(lists_dir, &[])
}

pub fn catalog_json_with_custom(
    lists_dir: &str,
    custom_lists: &[crate::config::RoutingListConfig],
) -> Value {
    let sync_meta = crate::lists_sync::load_sync_meta(lists_dir);
    let mut cats: Vec<Value> = CATEGORIES
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "name": c.name,
                "description": c.description,
            })
        })
        .collect();
    if !custom_lists.is_empty() {
        cats.push(json!({
            "id": "custom",
            "name": "Custom & Subscribed Lists",
            "description": "Admin-defined inline, URL subscription, and ASN prefix routing lists.",
        }));
    }

    let fmts: Vec<Value> = FORMATS
        .iter()
        .map(|(id, ext, label)| {
            json!({
                "id": id,
                "ext": ext,
                "label": label,
            })
        })
        .collect();

    let mut items: Vec<Value> = LISTS
        .iter()
        .map(|m| {
            let key = format!("{}/{}", m.category, m.id);
            let local_file = read_local_canonical(lists_dir, m.category, m.id).is_some();
            let count = resolve_list_entries(lists_dir, m.category, m.id)
                .map(|(_, e)| e.len())
                .unwrap_or(0);
            let meta_entry = sync_meta.get(&key);
            json!({
                "id": m.id,
                "category": m.category,
                "name": m.name,
                "description": m.description,
                "kind": m.kind,
                "default_policy": m.default_policy,
                "local_available": count > 0,
                "cached_locally": local_file,
                "entry_count": count,
                "last_sync_ts": meta_entry.map(|e| e.last_sync_ts).unwrap_or(0),
                "last_error": meta_entry.map(|e| e.last_error.as_str()).unwrap_or(""),
            })
        })
        .collect();

    for cl in custom_lists {
        if !cl.enabled || cl.tag.is_empty() {
            continue;
        }
        let key = format!("custom/{}", cl.tag);
        let local_entries = read_local_canonical(lists_dir, "custom", &cl.tag).unwrap_or_default();
        let inline_cnt = parse_inline_entries(&cl.inline_entries).len();
        let count = if local_entries.is_empty() { inline_cnt } else { local_entries.len() };
        let meta_entry = sync_meta.get(&key);
        items.push(json!({
            "id": cl.tag,
            "category": "custom",
            "name": cl.name,
            "description": format!("{} ({})", cl.source_type, cl.source_url),
            "kind": "mixed",
            "default_policy": "PROXY",
            "local_available": count > 0,
            "cached_locally": !local_entries.is_empty(),
            "entry_count": count,
            "last_sync_ts": meta_entry.map(|e| e.last_sync_ts).unwrap_or(0),
            "last_error": meta_entry.map(|e| e.last_error.as_str()).unwrap_or(""),
            "custom": true,
        }));
    }

    json!({
        "github_raw_base": GITHUB_LISTS_RAW_BASE,
        "categories": cats,
        "formats": fmts,
        "lists": items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_validation_rejects_traversal() {
        assert!(is_valid_slug("china-direct-ip"));
        assert!(is_valid_slug("cn"));
        assert!(!is_valid_slug(""));
        assert!(!is_valid_slug("../etc"));
        assert!(!is_valid_slug("a/b"));
        assert!(!is_valid_slug("CN"));
        assert!(!is_valid_slug("foo.txt"));
    }

    #[test]
    fn format_all_ten_formats() {
        let (meta, entries) = resolve_list_entries("/nonexistent", "social-gaming", "telegram").unwrap();
        assert!(!entries.is_empty());

        for (fmt, ext, _) in FORMATS {
            let (ctype, fname, body) = format_entries(meta, &entries, fmt, None).unwrap();
            assert!(!ctype.is_empty());
            assert!(fname.ends_with(&format!(".{}", ext)), "fname={}", fname);
            assert!(!body.is_empty(), "empty body for {}", fmt);
        }

        let (_, _, qx) = format_entries(meta, &entries, "qx", Some("US_EXIT")).unwrap();
        assert!(qx.contains("IP-CIDR,91.105.192.0/23,US_EXIT"));
        assert!(qx.contains("IP6-CIDR,2001:67c:4e8::/48,US_EXIT"));
        assert!(qx.contains("HOST-SUFFIX,telegram.org,US_EXIT"));

        let (_, _, sb) = format_entries(meta, &entries, "singbox", None).unwrap();
        let v: Value = serde_json::from_str(&sb).unwrap();
        assert_eq!(v["version"], 2);
        assert!(v["rules"][0]["domain_suffix"].is_array());
        assert!(v["rules"][0]["ip_cidr"].is_array());

        let (_, _, amz) = format_entries(meta, &entries, "amnezia", None).unwrap();
        let av: Value = serde_json::from_str(&amz).unwrap();
        assert!(av.is_array());

        let (_, _, wg) = format_entries(meta, &entries, "wireguard", None).unwrap();
        assert!(wg.contains("AllowedIPs = "));

        let (_, _, xr) = format_entries(meta, &entries, "xray", None).unwrap();
        let xv: Value = serde_json::from_str(&xr).unwrap();
        // Mixed list (telegram has both domains and IPs) emits 2 separate Xray rules for OR semantics
        assert!(xv.is_array(), "mixed list must emit array of rules, got: {}", xr);
        let arr = xv.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["type"], "field");
        assert_eq!(arr[0]["outboundTag"], "proxy");
        assert!(arr[0]["domain"].is_array() && arr[0].get("ip").is_none());
        assert_eq!(arr[1]["type"], "field");
        assert_eq!(arr[1]["outboundTag"], "proxy");
        assert!(arr[1]["ip"].is_array() && arr[1].get("domain").is_none());
    }

    #[test]
    fn fallback_url_and_local_override() {
        let url = github_fallback_url("countries", "cn", "clash").unwrap();
        assert_eq!(
            url,
            format!("{}/clash/countries/cn.yaml", GITHUB_LISTS_RAW_BASE)
        );
        assert!(github_fallback_url("../x", "cn", "plain").is_err());

        let dir = std::env::temp_dir().join("stealthtunnels_lists_test_override");
        let sub = dir.join("countries");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("cn.txt"), "# comment\n1.0.1.0/24\n2400:3200::/32\n").unwrap();
        let (_, entries) = resolve_list_entries(dir.to_str().unwrap(), "countries", "cn").unwrap();
        assert_eq!(entries, vec!["1.0.1.0/24", "2400:3200::/32"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
