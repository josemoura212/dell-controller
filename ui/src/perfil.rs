pub(crate) const MAX_NOME: usize = 20;
pub(crate) const MAX_PERFIS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gravacao {
    Nova,
    Substitui,
    NomeInvalido,
    Cheio,
}

pub(crate) fn ler_lista(texto: &str) -> Vec<String> {
    texto
        .split(',')
        .filter(|nome| !matches!(*nome, "" | "-"))
        .map(str::to_owned)
        .collect()
}

pub(crate) fn normalizar(texto: &str) -> String {
    texto
        .chars()
        .map(|letra| {
            if letra == ' ' {
                '-'
            } else {
                letra.to_ascii_lowercase()
            }
        })
        .collect()
}

pub(crate) fn valido(nome: &str) -> bool {
    (1..=MAX_NOME).contains(&nome.len())
        && nome != "-"
        && nome
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
}

pub(crate) fn gravacao(nome: &str, existentes: &[String]) -> Gravacao {
    if !valido(nome) {
        Gravacao::NomeInvalido
    } else if existentes.iter().any(|existente| existente == nome) {
        Gravacao::Substitui
    } else if existentes.len() >= MAX_PERFIS {
        Gravacao::Cheio
    } else {
        Gravacao::Nova
    }
}

#[cfg(test)]
mod tests {
    use super::{Gravacao, MAX_NOME, MAX_PERFIS, gravacao, ler_lista, normalizar, valido};

    fn nomes(lista: &[&str]) -> Vec<String> {
        lista.iter().map(|nome| (*nome).to_owned()).collect()
    }

    #[test]
    fn le_a_lista() {
        assert_eq!(ler_lista("jogo,noite"), ["jogo", "noite"]);
        assert_eq!(ler_lista("noite"), ["noite"]);
        assert_eq!(ler_lista("-"), [""; 0]);
        assert_eq!(ler_lista(""), [""; 0]);
    }

    #[test]
    fn converte_maiuscula_e_espaco() {
        assert_eq!(normalizar("Meu Perfil_1"), "meu-perfil_1");
        assert_eq!(normalizar("noite"), "noite");
        assert_eq!(normalizar(""), "");
    }

    #[test]
    fn valida_o_nome_como_o_servico() {
        let limite = "a".repeat(MAX_NOME);
        let passou_do_limite = "a".repeat(MAX_NOME.saturating_add(1));
        for bom in ["a", "noite", "jogo_1", "a-b", "--", "0", limite.as_str()] {
            assert!(valido(bom), "{bom}");
        }
        for ruim in [
            "",
            "-",
            "Noite",
            "a b",
            "ação",
            "a.b",
            passou_do_limite.as_str(),
        ] {
            assert!(!valido(ruim), "{ruim}");
        }
    }

    #[test]
    fn botao_vira_substituir_so_com_nome_existente() {
        let salvos = nomes(&["jogo", "noite"]);
        assert_eq!(gravacao("manha", &salvos), Gravacao::Nova);
        assert_eq!(gravacao("noite", &salvos), Gravacao::Substitui);
        assert_eq!(gravacao("Noite", &salvos), Gravacao::NomeInvalido);
        assert_eq!(gravacao("", &salvos), Gravacao::NomeInvalido);
    }

    #[test]
    fn com_dez_perfis_so_substitui() {
        let todos: Vec<String> = (0..MAX_PERFIS).map(|n| format!("p{n}")).collect();
        assert_eq!(gravacao("novo", &todos), Gravacao::Cheio);
        assert_eq!(gravacao("p3", &todos), Gravacao::Substitui);
    }
}
