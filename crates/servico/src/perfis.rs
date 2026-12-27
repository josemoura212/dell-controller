use std::fmt::{self, Write};

use anyhow::{Context, Result, bail};

use crate::comando::{Bateria, Estado, Luz, Modo, Velocidade, ler_brilho, ou_traco};
use crate::curva::Curva;

const MAX_PERFIS: usize = 10;
const MAX_NOME: usize = 20;

/// Só `a-z`, `0-9`, `-` e `_`, e o serviço roda como root: o nome nunca vira caminho de arquivo.
/// O zero preenche o fim; nenhum caractere válido é zero, então a ordem dos bytes é a alfabética.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Nome([u8; MAX_NOME]);

impl Nome {
    pub(crate) fn ler(texto: &str) -> Result<Self> {
        let valido = (1..=MAX_NOME).contains(&texto.len())
            && texto != "-"
            && texto
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'));
        if !valido {
            bail!(
                "nome de perfil inválido: {texto} (use 1 a {MAX_NOME} caracteres entre a-z, 0-9, - e _; só \"-\" não vale)"
            );
        }
        let mut bytes = [0; MAX_NOME];
        for (vaga, byte) in bytes.iter_mut().zip(texto.bytes()) {
            *vaga = byte;
        }
        Ok(Self(bytes))
    }
}

impl fmt::Display for Nome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .take_while(|byte| **byte != 0)
            .try_for_each(|byte| f.write_char(char::from(*byte)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Perfil {
    pub(crate) modo: Modo,
    pub(crate) luz: Option<Luz>,
    pub(crate) brilho: Option<u8>,
    pub(crate) velocidade: Velocidade,
    pub(crate) bateria: Bateria,
    pub(crate) curva: Curva,
}

impl Perfil {
    fn gravar(self) -> String {
        format!(
            "modo={} luz={} brilho={} velocidade={} bateria={} curva={}",
            self.modo.nome(),
            ou_traco(self.luz),
            ou_traco(self.brilho),
            self.velocidade,
            self.bateria.nome(),
            self.curva
        )
    }

    fn ler(texto: &str) -> Result<Self> {
        let campo = |nome: &str| {
            let valor = texto.split_whitespace().find_map(|par| {
                par.split_once('=')
                    .filter(|(chave, _)| *chave == nome)
                    .map(|(_, valor)| valor)
            });
            valor.with_context(|| format!("campo {nome} ausente"))
        };
        let luz = Some(campo("luz")?).filter(|valor| *valor != "-");
        let brilho = Some(campo("brilho")?).filter(|valor| *valor != "-");
        Ok(Self {
            modo: Modo::ler(campo("modo")?)?,
            luz: luz.map(Luz::ler).transpose()?,
            brilho: brilho.map(ler_brilho).transpose()?,
            velocidade: Velocidade::ler(campo("velocidade")?)?,
            bateria: Bateria::ler(campo("bateria")?)?,
            curva: campo("curva")
                .ok()
                .map(Curva::ler_gravada)
                .transpose()?
                .unwrap_or_default(),
        })
    }
}

fn ler_linha(linha: &str) -> Result<(Nome, Perfil)> {
    let nome = linha.split_whitespace().next().context("linha sem nome")?;
    Ok((Nome::ler(nome)?, Perfil::ler(linha)?))
}

/// Em ordem alfabética pelo nome, sem repetição.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Perfis(Vec<(Nome, Perfil)>);

impl Perfis {
    pub(crate) fn salvar(&self, nome: Nome, perfil: Perfil) -> Result<Self> {
        let novo = !self.0.iter().any(|(existente, _)| *existente == nome);
        if novo && self.0.len() >= MAX_PERFIS {
            bail!("já há {MAX_PERFIS} perfis; apague um antes de salvar outro");
        }
        let mut todos: Vec<(Nome, Perfil)> = self
            .0
            .iter()
            .filter(|(existente, _)| *existente != nome)
            .copied()
            .collect();
        todos.push((nome, perfil));
        todos.sort_unstable_by_key(|(chave, _)| *chave);
        Ok(Self(todos))
    }

    pub(crate) fn apagar(&self, nome: Nome) -> Result<Self> {
        self.obter(nome)?;
        Ok(Self(
            self.0
                .iter()
                .filter(|(existente, _)| *existente != nome)
                .copied()
                .collect(),
        ))
    }

    pub(crate) fn obter(&self, nome: Nome) -> Result<Perfil> {
        self.0
            .iter()
            .find(|(existente, _)| *existente == nome)
            .map(|(_, perfil)| *perfil)
            .with_context(|| format!("perfil {nome} não existe"))
    }

    pub(crate) fn lista(&self) -> String {
        if self.0.is_empty() {
            return "-".to_owned();
        }
        self.0
            .iter()
            .map(|(nome, _)| nome.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    pub(crate) fn campos_do_status(&self, estado: Estado) -> String {
        let atual = estado.perfil();
        let igual = self
            .0
            .iter()
            .find(|(_, perfil)| *perfil == atual)
            .map(|(nome, _)| *nome);
        format!("perfil={} perfis={}", ou_traco(igual), self.lista())
    }

    pub(crate) fn gravar(&self) -> String {
        self.0
            .iter()
            .map(|(nome, perfil)| format!("{nome} {}\n", perfil.gravar()))
            .collect::<Vec<_>>()
            .concat()
    }

    /// Linha estragada ou perfil além do limite viram aviso, não erro.
    pub(crate) fn ler(texto: &str) -> (Self, Vec<String>) {
        let mut guardados = Self::default();
        let mut avisos = Vec::new();
        let linhas = texto
            .lines()
            .enumerate()
            .filter(|(_, linha)| !linha.trim().is_empty());
        for (numero, linha) in linhas {
            let lido = ler_linha(linha).and_then(|(nome, perfil)| guardados.salvar(nome, perfil));
            match lido {
                Ok(novos) => guardados = novos,
                Err(erro) => avisos.push(format!(
                    "perfil ignorado na linha {}: {erro:#}",
                    numero.saturating_add(1)
                )),
            }
        }
        (guardados, avisos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comando::Comando;

    fn nome_de(texto: &str) -> Nome {
        Nome::ler(texto).unwrap()
    }

    fn aplicar(estado: Estado, linha: &str) -> Estado {
        estado.com(Comando::ler(linha).unwrap()).unwrap()
    }

    fn estado_com(linhas: &[&str]) -> Estado {
        linhas
            .iter()
            .fold(Estado::default(), |estado, linha| aplicar(estado, linha))
    }

    fn guardar(todos: &Perfis, texto: &str, estado: Estado) -> Perfis {
        todos.salvar(nome_de(texto), estado.perfil()).unwrap()
    }

    fn cheio() -> Perfis {
        (0..MAX_PERFIS).fold(Perfis::default(), |todos, indice| {
            guardar(&todos, &format!("p{indice}"), Estado::default())
        })
    }

    #[test]
    fn le_os_comandos_de_perfil() {
        let pedido = |linha| Comando::ler(linha).unwrap();
        assert_eq!(
            pedido("perfil salvar noite"),
            Comando::PerfilSalvar(nome_de("noite"))
        );
        assert_eq!(
            pedido("perfil usar noite"),
            Comando::PerfilUsar(nome_de("noite"))
        );
        assert_eq!(
            pedido("perfil apagar a-b_9"),
            Comando::PerfilApagar(nome_de("a-b_9"))
        );
        assert_eq!(pedido("perfil lista"), Comando::PerfilLista);
    }

    #[test]
    fn recusa_comandos_de_perfil_invalidos() {
        let longo = format!("perfil salvar {}", "a".repeat(21));
        let invalidos = [
            "perfil",
            "perfil salvar",
            "perfil usar",
            "perfil apagar",
            "perfil lista noite",
            "perfil salvar a b",
            "perfil salvar Noite",
            "perfil salvar -",
            "perfil salvar ../x",
            "perfil salvar a/b",
            "perfil trocar noite",
            longo.as_str(),
        ];
        for linha in invalidos {
            assert!(Comando::ler(linha).is_err(), "{linha}");
        }
    }

    #[test]
    fn nome_vai_de_1_a_20_caracteres_permitidos() {
        let maximo = "a".repeat(MAX_NOME);
        for valido in ["a", "noite", "a-b_9", "0", "_", "--", maximo.as_str()] {
            assert_eq!(nome_de(valido).to_string(), valido);
        }
        let longo = "a".repeat(21);
        for invalido in [
            "",
            "-",
            "Noite",
            "a b",
            "a.b",
            "a/b",
            "..",
            "ação",
            longo.as_str(),
        ] {
            assert!(Nome::ler(invalido).is_err(), "{invalido}");
        }
    }

    #[test]
    fn salvar_grava_e_o_mesmo_nome_substitui() {
        let primeiro = estado_com(&["modo max", "luz fixa FF0000"]);
        let segundo = estado_com(&["modo silencio", "luz espectro"]);
        let todos = guardar(&Perfis::default(), "noite", primeiro);
        assert_eq!(todos.obter(nome_de("noite")).unwrap(), primeiro.perfil());
        let todos = guardar(&todos, "noite", segundo);
        assert_eq!(todos.obter(nome_de("noite")).unwrap(), segundo.perfil());
        assert_eq!(todos.lista(), "noite");
    }

    #[test]
    fn recusa_o_decimo_primeiro_mas_aceita_trocar_com_a_lista_cheia() {
        let todos = cheio();
        assert_eq!(todos.0.len(), MAX_PERFIS);
        assert!(
            todos
                .salvar(nome_de("extra"), Estado::default().perfil())
                .is_err()
        );
        let outro = estado_com(&["modo max"]);
        let trocados = todos.salvar(nome_de("p3"), outro.perfil()).unwrap();
        assert_eq!(trocados.0.len(), MAX_PERFIS);
        assert_eq!(trocados.obter(nome_de("p3")).unwrap(), outro.perfil());
    }

    #[test]
    fn lista_em_ordem_alfabetica_ou_traco() {
        assert_eq!(Perfis::default().lista(), "-");
        let base = Estado::default();
        let todos = ["zeta", "alfa", "a-1", "a_1", "alfa2", "9", "b"]
            .iter()
            .fold(Perfis::default(), |todos, texto| {
                guardar(&todos, texto, base)
            });
        assert_eq!(todos.lista(), "9,a-1,a_1,alfa,alfa2,b,zeta");
    }

    #[test]
    fn apagar_tira_so_o_nome_pedido_e_recusa_o_que_nao_existe() {
        let base = Estado::default();
        let todos = guardar(&guardar(&Perfis::default(), "a", base), "b", base);
        let restantes = todos.apagar(nome_de("a")).unwrap();
        assert_eq!(restantes.lista(), "b");
        assert_eq!(todos.lista(), "a,b");
        assert!(restantes.apagar(nome_de("a")).is_err());
        assert!(restantes.obter(nome_de("a")).is_err());
        let vazios = restantes.apagar(nome_de("b")).unwrap();
        assert_eq!(vazios.lista(), "-");
        assert_eq!(vazios.gravar(), "");
    }

    #[test]
    fn usar_aplica_tudo_e_retoma_a_luz_suspensa() {
        let salvo = estado_com(&[
            "modo max",
            "luz fixa FF0000",
            "brilho 40",
            "velocidade 1800",
            "bateria igual",
        ]);
        let antes = estado_com(&[
            "luz espectro",
            "velocidade 2500",
            "velocidade salvar",
            "velocidade media",
            "luz suspender",
        ]);
        assert_eq!(antes.brilho_aplicado(), Some(0));
        let depois = antes.com_perfil(salvo.perfil());
        assert_eq!(depois.perfil(), salvo.perfil());
        assert_eq!(depois.brilho_aplicado(), Some(40));
        assert!(depois.gravar().contains("velocidades=2500\n"));
    }

    #[test]
    fn usar_perfil_de_luz_apagada_guarda_a_ultima_luz_acesa() {
        let apagada = estado_com(&["luz apagada"]);
        let verde = estado_com(&["luz fixa 00FF00"]);
        let depois = verde.com_perfil(apagada.perfil());
        assert_eq!(depois.luz, Some(Luz::Apagada));
        assert!(depois.gravar().contains("ultima_luz=fixa:00FF00\n"));
        let azul = estado_com(&["luz fixa 0000FF"]);
        let acesa = apagada.com_perfil(azul.perfil());
        assert!(acesa.gravar().contains("ultima_luz=fixa:0000FF\n"));
    }

    #[test]
    fn comando_de_perfil_nao_passa_pelo_estado() {
        for comando in [
            Comando::PerfilLista,
            Comando::PerfilUsar(nome_de("a")),
            Comando::PerfilSalvar(nome_de("a")),
            Comando::PerfilApagar(nome_de("a")),
        ] {
            assert!(Estado::default().com(comando).is_err());
        }
    }

    #[test]
    fn arquivo_vai_e_volta() {
        let zonas = estado_com(&[
            "luz zonas FF0000 00FF00 0000FF FFFFFF",
            "brilho 70",
            "velocidade 1800",
            "bateria apagada",
            "modo silencio",
        ]);
        let todos = guardar(&Perfis::default(), "zonas", zonas);
        let todos = guardar(&todos, "vazio", Estado::default());
        let todos = guardar(&todos, "max", estado_com(&["modo max"]));
        let texto = todos.gravar();
        assert_eq!(texto.lines().count(), 3);
        assert!(texto.contains(
            "vazio modo=auto luz=- brilho=- velocidade=media bateria=meio curva=padrao\n"
        ));
        let (lidos, avisos) = Perfis::ler(&texto);
        assert_eq!(lidos, todos);
        assert_eq!(avisos, Vec::<String>::new());
    }

    #[test]
    fn perfil_guarda_a_curva_e_sem_curva_vale_a_padrao() {
        let silenciosa = estado_com(&["modo max", "curva silenciosa"]);
        let livre = estado_com(&["curva 50:0 65:40 75:110 82:200 86:255"]);
        let todos = guardar(&Perfis::default(), "quieto", silenciosa);
        let todos = guardar(&todos, "livre", livre);
        let texto = todos.gravar();
        assert!(texto.contains(" curva=silenciosa\n"), "{texto}");
        assert!(
            texto.contains(" curva=50:0,65:40,75:110,82:200,86:255\n"),
            "{texto}"
        );
        let (lidos, avisos) = Perfis::ler(&texto);
        assert_eq!(lidos, todos);
        assert_eq!(avisos, Vec::<String>::new());
        assert_eq!(
            lidos.obter(nome_de("quieto")).unwrap().curva,
            Curva::silenciosa()
        );

        let antigo = "velho modo=max luz=- brilho=- velocidade=media bateria=meio\n";
        let (lidos, avisos) = Perfis::ler(antigo);
        assert_eq!(avisos, Vec::<String>::new());
        assert_eq!(
            lidos.obter(nome_de("velho")).unwrap().curva,
            Curva::padrao()
        );
        assert_eq!(
            lidos.obter(nome_de("velho")).unwrap(),
            estado_com(&["modo max"]).perfil()
        );
    }

    #[test]
    fn perfil_com_curva_estragada_e_ignorado() {
        let texto = "bom modo=auto luz=- brilho=- velocidade=media bateria=meio curva=silenciosa\n\
                     ruim modo=auto luz=- brilho=- velocidade=media bateria=meio curva=50:0,86:254\n\
                     piso modo=auto luz=- brilho=- velocidade=media bateria=meio curva=30:0,74:0,86:255\n\
                     vazia modo=auto luz=- brilho=- velocidade=media bateria=meio curva=\n";
        let (lidos, avisos) = Perfis::ler(texto);
        assert_eq!(lidos.lista(), "bom");
        assert_eq!(avisos.len(), 3);
        assert!(avisos.first().unwrap().contains("linha 2"), "{avisos:?}");
    }

    #[test]
    fn arquivo_vazio_e_nenhum_perfil() {
        assert_eq!(Perfis::ler(""), (Perfis::default(), Vec::new()));
    }

    #[test]
    fn linha_estragada_e_ignorada_sem_derrubar_as_outras() {
        let texto = "bom modo=auto luz=- brilho=- velocidade=media bateria=meio\n\
                     ruim modo=turbo luz=- brilho=- velocidade=media bateria=meio\n\
                     Maiusculo modo=auto luz=- brilho=- velocidade=media bateria=meio\n\
                     sem-bateria modo=auto luz=- brilho=- velocidade=media\n\
                     lixo\n\
                     \n\
                     otimo modo=max luz=fixa:FF0000 brilho=50 velocidade=1800 bateria=igual\n";
        let (lidos, avisos) = Perfis::ler(texto);
        assert_eq!(lidos.lista(), "bom,otimo");
        assert_eq!(avisos.len(), 4);
        assert!(avisos.first().unwrap().contains("linha 2"), "{avisos:?}");
    }

    #[test]
    fn arquivo_acima_do_limite_guarda_so_os_dez_primeiros() {
        let texto = (0..=MAX_PERFIS)
            .map(|indice| {
                format!("p{indice} modo=auto luz=- brilho=- velocidade=media bateria=meio\n")
            })
            .collect::<Vec<_>>()
            .concat();
        let (lidos, avisos) = Perfis::ler(&texto);
        assert_eq!(lidos.0.len(), MAX_PERFIS);
        assert_eq!(lidos.lista(), "p0,p1,p2,p3,p4,p5,p6,p7,p8,p9");
        assert_eq!(avisos.len(), 1);
    }

    #[test]
    fn status_mostra_o_perfil_atual_e_a_lista() {
        let atual = estado_com(&["modo max", "luz fixa FF0000"]);
        assert_eq!(
            Perfis::default().campos_do_status(atual),
            "perfil=- perfis=-"
        );
        let todos = guardar(&Perfis::default(), "zeta", atual);
        let todos = guardar(&todos, "alfa", atual);
        let outro = estado_com(&["modo silencio"]);
        let todos = guardar(&todos, "meio", outro);
        let lista = "alfa,meio,zeta";
        assert_eq!(
            todos.campos_do_status(atual),
            format!("perfil=alfa perfis={lista}")
        );
        assert_eq!(
            todos.campos_do_status(outro),
            format!("perfil=meio perfis={lista}")
        );
        let suspenso = aplicar(atual, "luz suspender");
        assert_eq!(
            todos.campos_do_status(suspenso),
            format!("perfil=alfa perfis={lista}")
        );
        let diferente = estado_com(&["modo auto"]);
        assert_eq!(
            todos.campos_do_status(diferente),
            format!("perfil=- perfis={lista}")
        );
    }

    #[test]
    fn status_do_perfil_compara_a_curva() {
        let padrao = estado_com(&["modo max"]);
        let todos = guardar(&Perfis::default(), "jogo", padrao);
        let silenciosa = aplicar(padrao, "curva silenciosa");
        assert_eq!(todos.campos_do_status(silenciosa), "perfil=- perfis=jogo");
        let todos = guardar(&todos, "quieto", silenciosa);
        assert_eq!(
            todos.campos_do_status(silenciosa),
            "perfil=quieto perfis=jogo,quieto"
        );
        assert_eq!(
            todos.campos_do_status(padrao),
            "perfil=jogo perfis=jogo,quieto"
        );
        let usado = padrao.com_perfil(todos.obter(nome_de("quieto")).unwrap());
        assert_eq!(usado.curva, Curva::silenciosa());
    }
}
