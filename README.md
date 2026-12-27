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
dell luz suspender                            # apaga o teclado sem mudar a luz escolhida
dell luz retomar                              # volta ao efeito, brilho e velocidade de antes
dell bateria meio                             # brilho fora da tomada: igual, meio (padrão) ou apagada
dell perfil salvar noite                      # grava modo, luz, brilho, velocidade e bateria; mesmo nome substitui
dell perfil usar noite                        # aplica tudo de uma vez e retoma a luz se estava suspensa
dell perfil apagar noite
dell perfil lista                             # nomes em ordem alfabética, separados por vírgula, ou "-"
```

As velocidades salvas aparecem depois das três prontas no menu da bandeja e sobrevivem a reinício. Salvar e esquecer só existem pelo comando e pela tela.

`suspender` só baixa o brilho do teclado a 0, sem regravar o efeito, e `retomar` devolve o brilho escolhido. A suspensão não é gravada: um reinício do serviço volta com a luz escolhida. Suspender duas vezes ou retomar sem suspender não muda nada. Mudar a luz, o brilho ou a velocidade, ou apertar a tecla da luz, também retoma. Sem nenhuma luz escolhida, o serviço não mexe no teclado.

`bateria` vale só fora da tomada e é gravado: `igual` usa as mesmas cores da tomada, `meio` (padrão) reduz as cores fixas, em zonas e de respirar à metade, e `apagada` apaga o teclado. Espectro e arco-íris sempre mantiveram as cores da tomada na bateria, então para eles `igual` e `meio` não mudam nada.

Perfis têm de 1 a 20 caracteres entre `a-z`, `0-9`, `-` e `_` (só `-` não vale), até 10, e ficam em `/var/lib/dell-controller/perfis`. Um perfil não guarda a lista de velocidades salvas nem a suspensão. O `dell` mostra `perfil` (o primeiro, em ordem alfabética, cujos valores são iguais ao estado atual, ou `-`) e `perfis`. Perfil estragado no arquivo é ignorado e registrado no journal. A bandeja ganha o submenu "Perfis" quando há algum.

### Trocar de perfil sozinho

O `dell avisos` (o serviço `dell-avisos`, não o serviço root) usa um perfil quando um programa entra em foco no Hyprland e devolve o de antes quando ele sai. Sem o arquivo `~/.config/dell-controller/programas` (ou `$XDG_CONFIG_HOME/dell-controller/programas`) ou com ele vazio, nada muda. Exemplo:

```
# <classe da janela> = <perfil>
cyberpunk2077.exe = jogo
steam_app_1091500 = jogo

# perfis para quando não há programa com regra em foco
@bateria = economia
@tomada = normal
```

- A classe vale inteira e sem diferenciar maiúsculas; se houver duas linhas para a mesma classe, vale a primeira. Para descobrir a classe, deixe a janela em foco e rode `hyprctl activewindow` (campo `class`), ou veja todas com `hyprctl clients`.
- Prioridade: programa em foco com regra, depois `@bateria`/`@tomada`, depois o que estava antes. Só troca depois de 1 segundo no mesmo programa.
- Ao entrar numa regra vindo de fora de qualquer regra, o perfil em uso é guardado e volta quando a última regra sai. Se o `perfil` do `dell` for `-`, não há o que devolver e a configuração fica como está: salve um perfil do uso normal (`dell perfil salvar normal`) antes.
- Mudar à mão durante a regra (por exemplo pela bandeja) é respeitado: a regra não é reaplicada enquanto o mesmo programa seguir em foco, e a saída não desfaz a mudança. Dois perfis com valores idênticos também contam como mudança à mão, porque o `dell` só mostra o primeiro em ordem alfabética.
- O arquivo é relido quando a data de modificação muda. Linha inválida e perfil que não existe vão para `journalctl --user -u dell-avisos`, uma vez por ocorrência. O título da janela nunca é registrado.
- Precisa do `HYPRLAND_INSTANCE_SIGNATURE` no ambiente do `dell-avisos`. Sem Hyprland ou com o socket fora do ar, tenta de novo com espera de até 30 segundos e os avisos seguem funcionando.

### Apagar a luz ao ficar parado

No `~/.config/hypr/hypridle.conf`, junto dos outros `listener`:

```
listener {
    timeout = 120
    on-timeout = dell luz suspender
    on-resume = dell luz retomar
}
```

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
