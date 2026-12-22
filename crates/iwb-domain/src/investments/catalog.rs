use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Evidence-type classification distinguishing real products from indices and proxies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceType {
    InvestableProduct,
    ReferenceIndex,
    RetailTreasurySimulation,
    EconomicProxy,
}

impl EvidenceType {
    pub fn from_source_kind(source_kind: &str) -> Self {
        match source_kind {
            "listed_security" | "model_portfolio" | "custom_portfolio" => Self::InvestableProduct,
            "fixed_income_index" => Self::ReferenceIndex,
            "tesouro_direct_strategy" => Self::RetailTreasurySimulation,
            _ => Self::EconomicProxy,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ProductProfile {
    pub investment_type_label: String,
    pub liquidity_label: String,
    pub tax_treatment_label: String,
    pub income_policy_label: String,
    pub fee_model_label: String,
    pub data_quality_label: String,
    pub investability_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CatalogComponent {
    pub component_id: String,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CatalogInstrument {
    pub instrument_id: String,
    pub label: String,
    pub ticker: Option<String>,
    pub category_id: String,
    pub category_label: String,
    pub description: String,
    pub rationale: String,
    pub risk_label: String,
    pub region_label: String,
    pub source_kind: String,
    pub evidence_type: EvidenceType,
    pub listed_on_b3: bool,
    pub uses_adjusted_close: bool,
    pub visible_in_catalog: bool,
    pub rebalance_frequency: Option<String>,
    pub proxy_kind: Option<String>,
    pub fixed_rate_annual: Option<f64>,
    pub spread_rate_annual: Option<f64>,
    pub components: Vec<CatalogComponent>,
    pub product_profile: ProductProfile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CatalogPreset {
    pub preset_id: String,
    pub label: String,
    pub description: String,
    pub asset_ids: Vec<String>,
    pub goal_label: String,
}

pub fn category_label(category_id: &str) -> &'static str {
    match category_id {
        "guided_portfolios" => "Carteiras guiadas",
        "custom_portfolios" => "Carteiras personalizadas",
        "stocks_brazil" => "Acoes brasileiras",
        "etfs_brazil" => "ETFs de bolsa local",
        "international_b3" => "Internacional pela B3",
        "fiis" => "FIIs",
        "fixed_income_b3" => "Renda fixa / juros na B3",
        "macro_proxies" => "Caixa, inflacao e retorno real",
        _ => "Outros",
    }
}

pub fn source_kind_label(source_kind: &str) -> &'static str {
    match source_kind {
        "listed_security" => "Ativos negociados",
        "model_portfolio" => "Carteiras guiadas",
        "custom_portfolio" => "Carteiras personalizadas",
        "fixed_income_index" => "Indices de renda fixa",
        "tesouro_direct_strategy" => "Tesouro Direto",
        "selic_proxy" => "Proxy de caixa",
        "rate_proxy" => "Proxy de taxa",
        "inflation_proxy" => "Proxy de inflacao",
        _ => "Outro",
    }
}

pub fn build_product_profile(source_kind: &str, category_id: &str) -> ProductProfile {
    match source_kind {
        "model_portfolio" | "custom_portfolio" => ProductProfile {
            investment_type_label: "Carteira modelo".into(),
            liquidity_label: "Depende dos componentes e do rebalanceamento.".into(),
            tax_treatment_label: "Impostos tratados pelos produtos internos quando aplicavel.".into(),
            income_policy_label: "Renda e valorizacao sao agregadas no retorno total.".into(),
            fee_model_label: "Sem taxa propria; componentes podem ter custos e spreads.".into(),
            data_quality_label: "Backtest composto por historico dos componentes.".into(),
            investability_label: "Modelo replicavel manualmente, nao um produto unico.".into(),
        },
        "tesouro_direct_strategy" => ProductProfile {
            investment_type_label: "Tesouro Direto".into(),
            liquidity_label: "Liquidez diaria via Tesouro Direto, sujeita a calendario e preco.".into(),
            tax_treatment_label: "IR regressivo e IOF estimados na visao liquida.".into(),
            income_policy_label: "Cupom e vencimentos sao aproximados pela estrategia de rolagem.".into(),
            fee_model_label: "Nao inclui spread operacional ou eventuais custos de corretora.".into(),
            data_quality_label: "Historico oficial de precos e taxas do Tesouro Direto.".into(),
            investability_label: "Produto de varejo real, modelado por regra de rolagem.".into(),
        },
        "fixed_income_index" => ProductProfile {
            investment_type_label: "Indice de renda fixa".into(),
            liquidity_label: "Nao e produto negociavel diretamente.".into(),
            tax_treatment_label: "Indice teorico bruto, salvo quando estudo aplicar visao liquida.".into(),
            income_policy_label: "Retorno total do indice, sem fluxo de caixa individual.".into(),
            fee_model_label: "Sem taxa de produto; ETFs/fundos reais podem divergir.".into(),
            data_quality_label: "Serie historica de indice usada para metodologia.".into(),
            investability_label: "Referencia teorica, nao produto de prateleira.".into(),
        },
        "selic_proxy" | "rate_proxy" | "inflation_proxy" => ProductProfile {
            investment_type_label: "Proxy macro".into(),
            liquidity_label: "Referencia didatica, nao produto compravel diretamente.".into(),
            tax_treatment_label: "Sem tributacao de produto modelada neste proxy.".into(),
            income_policy_label: "Acumulacao por taxa ou indice.".into(),
            fee_model_label: "Sem taxa de administracao ou spread.".into(),
            data_quality_label: "Serie macro transformada em curva comparativa.".into(),
            investability_label: "Proxy para decisao, nao instrumento investivel.".into(),
        },
        _ if category_id == "fiis" => ProductProfile {
            investment_type_label: "FII listado".into(),
            liquidity_label: "Negociado em bolsa; liquidez depende do fundo.".into(),
            tax_treatment_label: "Rendimentos podem ser isentos; ganho de capital tem regras proprias.".into(),
            income_policy_label: "Cota ajustada aproxima retorno total, sem calendario mensal detalhado.".into(),
            fee_model_label: "Taxas do fundo ja afetam a cota; spread de negociacao nao modelado.".into(),
            data_quality_label: "Serie ajustada em bolsa, sujeita a historico mais curto.".into(),
            investability_label: "Produto listado compravel na B3.".into(),
        },
        _ if category_id == "international_b3" => ProductProfile {
            investment_type_label: "ETF/BDR internacional pela B3".into(),
            liquidity_label: "Negociado em reais na B3; liquidez varia por produto.".into(),
            tax_treatment_label: "Tributacao de renda variavel local nao e modelada no catalogo.".into(),
            income_policy_label: "Serie ajustada aproxima dividendos/eventos no retorno total.".into(),
            fee_model_label: "Taxas do ETF/BDR e tracking error podem afetar o retorno.".into(),
            data_quality_label: "Historico local em reais; pode ser mais curto que o ativo original.".into(),
            investability_label: "Produto listado na B3 ou proxy local de exposicao global.".into(),
        },
        _ if category_id == "fixed_income_b3" => ProductProfile {
            investment_type_label: "ETF de renda fixa listado".into(),
            liquidity_label: "Negociado em bolsa; liquidez e spread variam por ETF.".into(),
            tax_treatment_label: "Imposto do produto listado nao e separado neste catalogo.".into(),
            income_policy_label: "Retorno total via cota ajustada, sem fluxo de cupons separado.".into(),
            fee_model_label: "Taxa do ETF e tracking error aparecem indiretamente na cota.".into(),
            data_quality_label: "Historico de produto investivel, normalmente mais curto que indices.".into(),
            investability_label: "Produto listado compravel na B3.".into(),
        },
        _ => ProductProfile {
            investment_type_label: "Acao listada".into(),
            liquidity_label: "Negociada em bolsa; liquidez depende do papel.".into(),
            tax_treatment_label: "Tributacao de renda variavel nao e aplicada no catalogo.".into(),
            income_policy_label: "Serie ajustada aproxima dividendos, JCP e eventos no retorno total.".into(),
            fee_model_label: "Corretagem, spread e emolumentos nao modelados.".into(),
            data_quality_label: "Historico ajustado de mercado.".into(),
            investability_label: "Ativo listado compravel na B3.".into(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn make_instrument(
    id: &str,
    label: &str,
    ticker: Option<&str>,
    category_id: &str,
    description: &str,
    rationale: &str,
    risk_label: &str,
    region_label: &str,
    source_kind: &str,
    listed_on_b3: bool,
    visible_in_catalog: bool,
    rebalance_frequency: Option<&str>,
    proxy_kind: Option<&str>,
    fixed_rate_annual: Option<f64>,
    spread_rate_annual: Option<f64>,
    components: &[(&str, f64)],
) -> CatalogInstrument {
    CatalogInstrument {
        instrument_id: id.into(),
        label: label.into(),
        ticker: ticker.map(str::to_string),
        category_id: category_id.into(),
        category_label: category_label(category_id).into(),
        description: description.into(),
        rationale: rationale.into(),
        risk_label: risk_label.into(),
        region_label: region_label.into(),
        source_kind: source_kind.into(),
        evidence_type: EvidenceType::from_source_kind(source_kind),
        listed_on_b3,
        uses_adjusted_close: true,
        visible_in_catalog,
        rebalance_frequency: rebalance_frequency.map(str::to_string),
        proxy_kind: proxy_kind.map(str::to_string),
        fixed_rate_annual,
        spread_rate_annual,
        components: components
            .iter()
            .map(|&(cid, w)| CatalogComponent {
                component_id: cid.into(),
                weight: w,
            })
            .collect(),
        product_profile: build_product_profile(source_kind, category_id),
    }
}

const VIDEO_STOCK_SLEEVE: [(&str, f64); 7] = [
    ("ITUB4", 0.069942),
    ("BBSE3", 0.041908),
    ("TAEE11", 0.028035),
    ("SUZB3", 0.023121),
    ("FLRY3", 0.016185),
    ("SBSP3", 0.013873),
    ("VIVT3", 0.006936),
];

/// Return the full curated 61-instrument B3 catalog matching `catalog.py`.
pub fn curated_b3_catalog() -> Vec<CatalogInstrument> {
    let mut sardinha_orig = vec![("IMAB11", 0.25), ("SELIC_PROXY", 0.15), ("IRFM11", 0.10)];
    sardinha_orig.extend_from_slice(&VIDEO_STOCK_SLEEVE);
    sardinha_orig.extend_from_slice(&[
        ("QUAL", 0.05),
        ("VEA", 0.05),
        ("IAU", 0.05),
        ("XLP", 0.05),
        ("HGLG11", 0.05),
        ("KNRI11", 0.05),
    ]);

    let mut sardinha_b3 = vec![("IMAB11", 0.25), ("SELIC_PROXY", 0.15), ("IRFM11", 0.10)];
    sardinha_b3.extend_from_slice(&VIDEO_STOCK_SLEEVE);
    sardinha_b3.extend_from_slice(&[
        ("BQUA39", 0.05),
        ("ACWI11", 0.05),
        ("GOLD11", 0.05),
        ("BKXI39", 0.05),
        ("HGLG11", 0.05),
        ("KNRI11", 0.05),
    ]);

    let mut items = vec![
        make_instrument("SARDINHA40_ORIGINAL", "Carteira 40+ (video original)", None, "guided_portfolios", "Carteira-modelo inspirada no video do Investidor Sardinha para a faixa de 40+.", "Mistura preservacao, dividendos e exterior usando os exemplos internacionais citados no video.", "Media", "Brasil + exterior", "model_portfolio", false, true, Some("monthly"), None, None, None, &sardinha_orig),
        make_instrument("SARDINHA40_B3", "Carteira 40+ (versao B3)", None, "guided_portfolios", "Versao operacional na B3 da carteira 40+, com proxies locais e rebalanceamento mensal.", "Mantem a ideia central do video, mas substitui a sleeve internacional por proxies negociaveis na B3.", "Media", "Brasil + internacional via B3", "model_portfolio", true, true, Some("monthly"), None, None, None, &sardinha_b3),
    ];

    // Brazilian stocks (10)
    let stocks = [
        ("PETR4", "Acao liquida e representativa do setor de energia no Brasil.", "Alta"),
        ("VALE3", "Acao blue chip de mineracao, muito usada como referencia setorial.", "Alta"),
        ("ITUB4", "Banco grande, liquido e amplamente acompanhado pelo mercado.", "Media"),
        ("BBSE3", "Seguradora listada usada como proxy do bloco de seguradoras do video.", "Media"),
        ("TAEE11", "Utility eletrica usada como proxy da sleeve de energia eletrica.", "Media"),
        ("SUZB3", "Papel e celulose com receita dolarizada.", "Alta"),
        ("FLRY3", "Saude diagnostica listada na B3.", "Media"),
        ("SBSP3", "Saneamento basico em Sao Paulo.", "Media"),
        ("VIVT3", "Telecomunicacoes pagadora de dividendos.", "Media"),
        ("WEGE3", "Industria global brasileira com historico de crescimento.", "Media"),
    ];
    for (ticker, desc, risk) in stocks {
        items.push(make_instrument(ticker, ticker, Some(ticker), "stocks_brazil", desc, desc, risk, "Brasil", "listed_security", true, true, None, None, None, None, &[]));
    }

    // Local Brazil ETFs (4)
    for (ticker, desc, risk) in [
        ("BOVA11", "ETF que replica o Indice Bovespa (Ibovespa).", "Alta"),
        ("SMAL11", "ETF de Small Caps brasileiras.", "Alta"),
        ("DIVO11", "ETF de acoes brasileiras pagadoras de dividendos (IDIV).", "Media"),
        ("HASH11", "ETF de criptoativos (Nasdaq Crypto Index) listado na B3.", "Muito Alta"),
    ] {
        items.push(make_instrument(ticker, ticker, Some(ticker), "etfs_brazil", desc, desc, risk, "Brasil", "listed_security", true, true, None, None, None, None, &[]));
    }

    // International via B3 (10)
    for (ticker, desc, risk) in [
        ("IVVB11", "ETF na B3 que replica o S&P 500 em reais.", "Media"),
        ("ACWI11", "ETF na B3 de acoes globais desenvolvidas e emergentes.", "Media"),
        ("GOLD11", "ETF de ouro listado na B3.", "Media"),
        ("BQUA39", "BDR de ETF Quality (MSCI USA Quality).", "Media"),
        ("BKXI39", "BDR de ETF Global Consumer Staples.", "Media"),
        ("AAPL34", "BDR de Apple Inc.", "Alta"),
        ("MSFT34", "BDR de Microsoft Corp.", "Alta"),
        ("GOGL34", "BDR de Alphabet Inc.", "Alta"),
        ("TSLA34", "BDR de Tesla Inc.", "Muito Alta"),
        ("AMZO34", "BDR de Amazon.com Inc.", "Alta"),
    ] {
        items.push(make_instrument(ticker, ticker, Some(ticker), "international_b3", desc, desc, risk, "Global via B3", "listed_security", true, true, None, None, None, None, &[]));
    }

    // FIIs (6)
    for (ticker, desc) in [
        ("HGLG11", "FII de galpoes logisticos (CSHG Logistica)."),
        ("VISC11", "FII de shopping centers (Vinci Shopping Centers)."),
        ("KNCR11", "FII de recebiveis imobiliarios (Kinea Rendimentos)."),
        ("KNRI11", "FII hibrido de lajes e logistica (Kinea Renda Imobiliaria)."),
        ("XPLG11", "FII de galpoes logisticos (XP Log)."),
        ("MXRF11", "FII hibrido de CRI e permutas (Maxi Renda)."),
    ] {
        items.push(make_instrument(ticker, ticker, Some(ticker), "fiis", desc, desc, "Media", "Brasil", "listed_security", true, true, None, None, None, None, &[]));
    }

    // NTN-B & Fixed Income ETFs on B3 (5)
    for (ticker, desc) in [
        ("IMAB11", "ETF que replica o IMA-B (cesta completa de titulos IPCA+ / NTN-B)."),
        ("IMBB11", "ETF que replica o IMA-B (NTN-B) com foco em juros reais."),
        ("B5P211", "ETF que replica o IMA-B 5 (NTN-B ate 5 anos, menor duration)."),
        ("B5MB11", "ETF que replica o IMA-B 5+ (NTN-B acima de 5 anos, maior duration)."),
        ("IRFM11", "ETF que replica o IRF-M (titulos prefixados do Tesouro)."),
    ] {
        items.push(make_instrument(ticker, ticker, Some(ticker), "fixed_income_b3", desc, desc, "Baixa/Media", "Brasil", "listed_security", true, true, None, None, None, None, &[]));
    }

    // Fixed Income Reference Indices (CDI + ANBIMA IDkA) (8)
    for (id, label, desc) in [
        ("CDI_INDEX", "CDI (indice historico)", "Indice historico do CDI diario."),
        ("IDKA_PRE_1A", "IDkA Pre 1A", "Indice ANBIMA de juros prefixados com duration constante de 1 ano."),
        ("IDKA_PRE_2A", "IDkA Pre 2A", "Indice ANBIMA de juros prefixados com duration constante de 2 anos."),
        ("IDKA_PRE_3A", "IDkA Pre 3A", "Indice ANBIMA de juros prefixados com duration constante de 3 anos."),
        ("IDKA_PRE_5A", "IDkA Pre 5A", "Indice ANBIMA de juros prefixados com duration constante de 5 anos."),
        ("IDKA_IPCA_2A", "IDkA IPCA 2A", "Indice ANBIMA IPCA+ com duration constante de 2 anos."),
        ("IDKA_IPCA_3A", "IDkA IPCA 3A", "Indice ANBIMA IPCA+ com duration constante de 3 anos."),
        ("IDKA_IPCA_5A", "IDkA IPCA 5A", "Indice ANBIMA IPCA+ com duration constante de 5 anos."),
    ] {
        items.push(make_instrument(id, label, None, "fixed_income_b3", desc, desc, "Baixa/Media", "Brasil", "fixed_income_index", false, true, None, None, None, None, &[]));
    }

    // Tesouro Direto Retail Rolling Strategies (7)
    for (id, label, desc) in [
        ("TD_SELIC", "Tesouro Selic (rolagem oficial)", "Estrategia de rolagem oficial em Tesouro Selic."),
        ("TD_PREFIXADO_2A", "Tesouro Prefixado 2A (rolagem oficial)", "Estrategia de rolagem oficial em Tesouro Prefixado ~2 anos."),
        ("TD_PREFIXADO_3A", "Tesouro Prefixado 3A (rolagem oficial)", "Estrategia de rolagem oficial em Tesouro Prefixado ~3 anos."),
        ("TD_PREFIXADO_5A", "Tesouro Prefixado 5A (rolagem oficial)", "Estrategia de rolagem oficial em Tesouro Prefixado ~5 anos."),
        ("TD_IPCA_2A", "Tesouro IPCA+ 2A (rolagem oficial)", "Estrategia de rolagem oficial em Tesouro IPCA+ ~2 anos."),
        ("TD_IPCA_3A", "Tesouro IPCA+ 3A (rolagem oficial)", "Estrategia de rolagem oficial em Tesouro IPCA+ ~3 anos."),
        ("TD_IPCA_5A", "Tesouro IPCA+ 5A (rolagem oficial)", "Estrategia de rolagem oficial em Tesouro IPCA+ ~5 anos."),
    ] {
        items.push(make_instrument(id, label, None, "fixed_income_b3", desc, desc, "Baixa/Media", "Brasil", "tesouro_direct_strategy", false, true, None, None, None, None, &[]));
    }

    // Macro / Economic Proxies (5)
    items.push(make_instrument("SELIC_PROXY", "Tesouro Selic (proxy)", None, "fixed_income_b3", "Acumulacao por taxa SELIC diaria para representar caixa/Tesouro Selic via B3.", "Referencia defensiva de caixa.", "Baixa", "Brasil", "selic_proxy", false, true, None, Some("selic_daily"), None, None, &[]));
    items.push(make_instrument("CDI_PROXY", "CDI / taxa extramercado (proxy)", None, "macro_proxies", "Proxy didatica de CDI diario.", "Referencia pos-fixada.", "Baixa", "Brasil", "rate_proxy", false, true, None, Some("cdi_like_daily"), None, None, &[]));
    items.push(make_instrument("IPCA_PROXY", "IPCA / poder de compra", None, "macro_proxies", "Proxy de inflacao mensal pelo IPCA (BCB SGS 433).", "Referencia para medir poder de compra.", "Baixa", "Brasil", "inflation_proxy", false, true, None, Some("ipca_monthly"), None, None, &[]));
    items.push(make_instrument("PREFIXADO_11_PROXY", "Prefixado 11% a.a. (proxy)", None, "fixed_income_b3", "Proxy didatica de taxa fixa 11% a.a. sem marcacao a mercado.", "Hipotese pedagogica.", "Baixa", "Brasil", "rate_proxy", false, true, None, Some("fixed_rate"), Some(0.11), None, &[]));
    items.push(make_instrument("IPCA_PLUS_6_PROXY", "IPCA+ 6% a.a. (proxy)", None, "fixed_income_b3", "Proxy didatica de IPCA + 6% a.a. sem marcacao a mercado.", "Hipotese pedagogica de juro real.", "Baixa", "Brasil", "rate_proxy", false, true, None, Some("ipca_plus"), None, Some(0.06), &[]));

    // Original US ETFs used inside SARDINHA40_ORIGINAL (4, hidden from default B3 picker)
    for (ticker, label) in [
        ("QUAL", "QUAL (ETF original)"),
        ("VEA", "VEA (ETF original)"),
        ("IAU", "IAU (ETF original)"),
        ("XLP", "XLP (ETF original)"),
    ] {
        items.push(make_instrument(ticker, label, Some(ticker), "international_b3", "ETF internacional original citado na carteira modelo.", "Componente internacional da carteira 40+ original.", "Media", "Exterior", "listed_security", false, false, None, None, None, None, &[]));
    }

    items
}

/// Find one instrument by ID in the curated B3 catalog.
pub fn find_catalog_instrument(instrument_id: &str) -> Option<CatalogInstrument> {
    curated_b3_catalog()
        .into_iter()
        .find(|item| item.instrument_id == instrument_id)
}

/// Return all 14 beginner-friendly comparison presets matching `catalog.py`.
pub fn curated_presets() -> Vec<CatalogPreset> {
    let make = |id: &str, label: &str, goal: &str, desc: &str, assets: &[&str]| CatalogPreset {
        preset_id: id.into(),
        label: label.into(),
        description: desc.into(),
        asset_ids: assets.iter().map(|s| (*s).to_string()).collect(),
        goal_label: goal.into(),
    };
    vec![
        make("fixed_income_ipca_vs_cdi", "IPCA+ vs CDI (video)", "Renda fixa", "Compara CDI historico contra indices IDkA IPCA de 2, 3 e 5 anos.", &["CDI_INDEX", "IDKA_IPCA_2A", "IDKA_IPCA_3A", "IDKA_IPCA_5A"]),
        make("fixed_income_full_cycle", "Renda fixa por duration", "Renda fixa", "Estudo completo de duration em CDI, IDkA e Tesouro Direto.", &["CDI_INDEX", "IDKA_PRE_1A", "IDKA_PRE_2A", "IDKA_PRE_3A", "IDKA_PRE_5A", "IDKA_IPCA_2A", "IDKA_IPCA_3A", "IDKA_IPCA_5A", "TD_SELIC", "TD_PREFIXADO_2A", "TD_PREFIXADO_3A", "TD_PREFIXADO_5A", "TD_IPCA_2A", "TD_IPCA_3A", "TD_IPCA_5A"]),
        make("fixed_income_tesouro_real", "Tesouro Direto real", "Renda fixa", "Compara rolagem oficial de Tesouro Selic, Prefixado e IPCA+ contra CDI.", &["CDI_INDEX", "TD_SELIC", "TD_PREFIXADO_2A", "TD_PREFIXADO_5A", "TD_IPCA_2A", "TD_IPCA_5A"]),
        make("fixed_income_ntnb_etfs", "ETFs NTN-B historicos", "Renda fixa", "Compara ETFs listados de juros reais na B3 por duration.", &["IMAB11", "IMBB11", "B5P211", "B5MB11"]),
        make("first_steps", "Primeiros passos", "Equilibrado", "Quatro blocos fundamentais na B3: caixa, bolsa local, exterior e FII.", &["SELIC_PROXY", "BOVA11", "IVVB11", "HGLG11"]),
        make("balanced_b3", "Balanceado B3", "Equilibrado", "Adiciona juros reais (IMAB11) ao conjunto de primeiros passos.", &["SELIC_PROXY", "IMAB11", "BOVA11", "IVVB11", "HGLG11"]),
        make("income_focus", "Renda e defensividade", "Renda", "Combina caixa, juros reais e FIIs de tijolo e papel.", &["SELIC_PROXY", "CDI_PROXY", "IMAB11", "HGLG11", "MXRF11"]),
        make("real_return", "Retorno real", "Inflacao", "Foco em ganho acima do IPCA.", &["IPCA_PROXY", "SELIC_PROXY", "CDI_PROXY", "IPCA_PLUS_6_PROXY", "IMAB11"]),
        make("global_b3", "Global pela B3", "Global", "Exposicao internacional em reais via ETFs e BDRs na B3.", &["SELIC_PROXY", "IVVB11", "ACWI11", "AAPL34", "MSFT34", "GOGL34"]),
        make("global_bdr_growth", "BDRs de crescimento", "Crescimento", "Grandes empresas globais de tecnologia via BDRs.", &["SELIC_PROXY", "IVVB11", "AAPL34", "MSFT34", "GOGL34", "AMZO34", "TSLA34"]),
        make("fii_income_ladder", "FIIs por tipo", "Renda", "Compara FIIs de logistica, shoppings, hibridos e recebiveis.", &["SELIC_PROXY", "HGLG11", "KNRI11", "XPLG11", "VISC11", "MXRF11", "KNCR11"]),
        make("risk_spectrum", "Escada de risco", "Didatico", "Da menor volatilidade (Selic) ate cripto (HASH11).", &["SELIC_PROXY", "IMAB11", "BOVA11", "IVVB11", "HGLG11", "HASH11"]),
        make("sardinha_40_plus", "Carteira 40+ (video)", "Carteira guiada", "Compara a Carteira 40+ original e versao B3 contra Selic, BOVA11 e IVVB11.", &["SARDINHA40_ORIGINAL", "SARDINHA40_B3", "SELIC_PROXY", "BOVA11", "IVVB11"]),
        make("pre_retirement", "Pre-aposentadoria", "Aposentadoria", "Preservacao, juros reais e FIIs para transicao de fase.", &["SELIC_PROXY", "IPCA_PLUS_6_PROXY", "IMAB11", "HGLG11", "KNRI11"]),
    ]
}
