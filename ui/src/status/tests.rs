use super::{Cor, Curva, Faixa, Luz, Modo, Status, arredondar, ler_pontos};

#[test]
fn status_completo() {
    let linha = "modo=auto cpu_c=67 gpu_c=53 cpu_rpm=4594 gpu_rpm=4716 boost=158 limite_w=51 \
                 cpu_mhz=4500 luz=espectro brilho=100 gpu_mhz=465 gpu_w=7 gpu_limite_w=45 \
                 corte=nao velocidade=lenta velocidades=1800,2500";
    let status = Status::ler(linha).unwrap();
    assert_eq!(status.modo, Some(Modo::Auto));
    assert_eq!(status.boost, Some(158));
    assert_eq!(status.luz, Some(Luz::Espectro));
    assert_eq!(status.corte, Some(false));
    assert_eq!(status.velocidade, Some(3000));
    assert_eq!(status.velocidades, Some(vec![1800, 2500]));
}

#[test]
fn velocidade_em_ms_e_lista_vazia() {
    let status = Status::ler("modo=max velocidade=1800 velocidades=-").unwrap();
    assert_eq!(status.velocidade, Some(1800));
    assert_eq!(status.velocidades, Some(Vec::new()));
}

#[test]
fn servico_antigo_sem_velocidades() {
    let status = Status::ler("modo=auto velocidade=media").unwrap();
    assert_eq!(status.velocidade, Some(1200));
    assert_eq!(status.velocidades, None);
}

#[test]
fn velocidade_invalida() {
    assert!(Status::ler("modo=auto velocidade=100").is_err());
    assert!(Status::ler("modo=auto velocidades=1800,x").is_err());
}

#[test]
fn le_a_curva() {
    assert_eq!(Curva::ler("padrao"), Some(Curva::Padrao));
    assert_eq!(Curva::ler("silenciosa"), Some(Curva::Silenciosa));
    assert_eq!(Curva::ler("50:0,65:40,86:255"), Some(Curva::Livre));
    for invalida in ["", "rapida", "50:0,", "50", "50:256", "x:0", "50:0;65:40"] {
        assert_eq!(Curva::ler(invalida), None, "{invalida}");
    }
    assert_eq!(Curva::Padrao.comando(), Some("curva padrao"));
    assert_eq!(Curva::Silenciosa.comando(), Some("curva silenciosa"));
    assert_eq!(Curva::Livre.comando(), None);
}

#[test]
fn curva_do_status() {
    let livre = Status::ler("modo=auto curva=50:0,65:40,86:255").unwrap();
    assert_eq!(livre.curva, Some(Curva::Livre));
    let pronta = Status::ler("modo=auto curva=silenciosa").unwrap();
    assert_eq!(pronta.curva, Some(Curva::Silenciosa));
    assert_eq!(Status::ler("modo=auto").unwrap().curva, None);
    assert!(Status::ler("modo=auto curva=xyz").is_err());
}

#[test]
fn pontos_da_curva_livre_ficam_no_status() {
    let livre = Status::ler("modo=auto curva=50:0,65:40,86:255").unwrap();
    assert_eq!(
        livre.pontos_livres,
        Some(vec![(50, 0), (65, 40), (86, 255)])
    );
    let pronta = Status::ler("modo=auto curva=padrao").unwrap();
    assert_eq!(pronta.pontos_livres, None);
    assert_eq!(Status::ler("modo=auto").unwrap().pontos_livres, None);
}

#[test]
fn le_os_pontos() {
    assert_eq!(ler_pontos("50:0"), Some(vec![(50, 0)]));
    assert_eq!(ler_pontos("50:0,86:255"), Some(vec![(50, 0), (86, 255)]));
    for invalida in ["", "padrao", "50:0,", "50:256", "256:0", "50:0;60:1"] {
        assert_eq!(ler_pontos(invalida), None, "{invalida}");
    }
}

#[test]
fn perfil_e_perfis_do_status() {
    let status = Status::ler("modo=auto perfil=noite perfis=jogo,noite").unwrap();
    assert_eq!(status.perfil.as_deref(), Some("noite"));
    assert_eq!(
        status.perfis,
        Some(vec!["jogo".to_owned(), "noite".to_owned()])
    );
}

#[test]
fn sem_perfil_atual_e_sem_perfis_gravados() {
    let status = Status::ler("modo=auto perfil=- perfis=-").unwrap();
    assert_eq!(status.perfil, None);
    assert_eq!(status.perfis, Some(Vec::new()));
}

#[test]
fn servico_antigo_sem_perfis() {
    let status = Status::ler("modo=auto cpu_c=60").unwrap();
    assert_eq!(status.perfil, None);
    assert_eq!(status.perfis, None);
}

#[test]
fn rotulo_do_modo_max() {
    assert_eq!(Modo::Max.rotulo(), "G-Mode");
    assert_eq!(Modo::Max.palavra(), "max");
}

#[test]
fn status_com_traco() {
    let status = Status::ler("modo=max cpu_c=- luz=- corte=sim").unwrap();
    assert_eq!(status.modo, Some(Modo::Max));
    assert_eq!(status.cpu_c, None);
    assert_eq!(status.luz, None);
    assert_eq!(status.corte, Some(true));
}

#[test]
fn status_invalido() {
    assert!(Status::ler("").is_err());
    assert!(Status::ler("erro: comando inválido").is_err());
    assert!(Status::ler("modo=auto cpu_c=quente").is_err());
    assert!(Status::ler("cpu_c=60").is_err());
}

#[test]
fn hex() {
    assert_eq!(Cor::ler("#5cc8ff"), Some(Cor(0x005C_C8FF)));
    assert_eq!(Cor::ler("00FF00").unwrap().to_string(), "00FF00");
    assert_eq!(Cor::ler("5CC8F"), None);
    assert_eq!(Cor::ler("+5CC8F"), None);
    assert_eq!(Cor::de_canais(1.0, 0.0, 128.0 / 255.0), Cor(0x00FF_0080));
    assert_eq!(arredondar(99.6, 100), 100);
}

#[test]
fn luz_ida_e_volta() {
    let zonas = Luz::ler("zonas:FF0000,00FF00,0000FF,FFFFFF").unwrap();
    assert_eq!(zonas.comando(), "luz zonas FF0000 00FF00 0000FF FFFFFF");
    assert_eq!(Luz::ler("zonas:FF0000"), None);
}

#[test]
fn faixas() {
    assert_eq!(Faixa::de(84), Faixa::Normal);
    assert_eq!(Faixa::de(85), Faixa::Quente);
    assert_eq!(Faixa::de(92), Faixa::Quente);
    assert_eq!(Faixa::de(93), Faixa::Critica);
}
