# Dell Controller

Controle de ventoinhas, energia e luz do teclado para o Dell G15 5530 no Linux, escrito em Rust.

Substitui o `awccd`, o `thermald` e o `nvidia-powerd` por um serviço só. Foi testado em um único notebook: G15 5530, i5-13450HX, RTX 4050, Omarchy (Arch) com kernel 7.3. Em outro modelo, leia o código antes de instalar.

## O que faz

- Ajusta as ventoinhas pela temperatura e o limite do processador entre 30 e 55 W.
- A partir de 95 °C, põe as ventoinhas no máximo e reduz processador e placa juntos. Em 98 °C, vai direto a 30 W e 900 MHz. Só devolve depois de 10 segundos seguidos em 85 °C ou menos.
- Limita a placa a 2.100 MHz. No notebook de teste, acima disso ela caía do barramento (Xid 79).
- Controla a luz do teclado: cor fixa, quatro zonas, respirar, espectro e arco-íris, com brilho e velocidade.
- Alterna entre automático e máximo pela tecla G.
- Mostra um ícone na bandeja e avisa quando o modo ou a luz muda.
- Tem uma janela com temperaturas, modos, cores, brilho e velocidade. A cor muda com o modo: azul no silêncio, roxo no automático e verde no G-Mode.

## Requisitos

- Módulo `alienware_wmi` do kernel, com `platform_profile` e `fan*_boost`
- `nvidia-smi`, `libusb` e `libnotify`
- Rust, na versão de `rust-toolchain.toml`
- Usuário no grupo `wheel`

## Instalação

O instalador desliga o `nvidia-powerd`, o `thermald` e o `awccd`, se existirem.

```bash
cargo build --release
(cd ui && cargo build --release)   # opcional: a janela
pkexec "$PWD/ferramentas/instalar.sh"
systemctl --user enable --now dell-bandeja dell-avisos
```

Para remover e religar os serviços anteriores:

```bash
systemctl --user disable --now dell-bandeja dell-avisos
pkexec "$PWD/ferramentas/desfazer.sh"
```

## Uso

```bash
dell                                          # estado atual
dell modo auto                                # ou max, silencio, alternar
dell luz fixa FF6000
dell luz zonas FF0000 00FF00 0000FF FFFFFF
dell luz respirar 0000FF
dell luz espectro                             # ou arcoiris, apagada
dell velocidade lenta                         # ou media, rapida
dell velocidade 1800                          # livre, de 300 a 6000 ms por passo
dell velocidade salvar                        # guarda a atual na lista (até 5, só livres)
dell velocidade esquecer 1800                 # tira da lista
dell brilho 50
```

As velocidades salvas aparecem depois das três prontas no menu da bandeja e sobrevivem a reinício. Salvar e esquecer só existem pelo comando e pela tela.

O registro do serviço fica em `journalctl -u dell-controller`.

## Estrutura

| Pasta | Conteúdo |
|---|---|
| `crates/servico` | serviço e comando `dell` |
| `crates/bandeja` | ícone da bandeja |
| `crates/teclado` | protocolo USB da luz |
| `ui` | janela em GPUI, num workspace separado |
| `ferramentas` | instalação, remoção e teste de carga |

## Limitações

- Com o `nvidia-powerd` desligado, a placa fica limitada a 45 W no notebook de teste.
- O teste de 15 minutos de carga com este serviço ainda não foi feito.

## Créditos e licença

O protocolo da luz vem do [Dell-G-Series-Controller](https://github.com/cemkaya-mpi/Dell-G-Series-Controller), de Cem Kaya. O código das teclas foi identificado no fonte do [AWCC](https://github.com/tr1xem/AWCC).

O ícone usa o vetor da logo da Alienware publicado pelo [simple-icons](https://github.com/simple-icons/simple-icons) (CC0). Os olhos que acendem seguem a ideia do [alien-tools](https://github.com/T-Troll/alien-tools). Dell e Alienware são marcas da Dell Inc., e este projeto não tem vínculo com a empresa.

Distribuído sob a [GPL-3.0](LICENSE), a mesma licença do projeto de origem.
