# Dell Controller

Controle de ventoinhas, energia e luz do teclado para o Dell G15 5530 no Linux, escrito em Rust.

Substitui o `awccd`, o `thermald` e o `nvidia-powerd` por um serviço só. Foi testado em um único notebook: G15 5530, i5-13450HX, RTX 4050, Omarchy (Arch) com kernel 7.3. Em outro modelo, leia o código antes de instalar.

## O que faz

- Ajusta as ventoinhas pela temperatura e o limite do processador entre 30 e 55 W, ou até 70 W no G-Mode. Os dois máximos podem ser mudados com `dell limite`.
- Define a resposta do processador em cada modo: rápida no G-Mode, equilibrada no Auto e econômica no Silêncio. Esse ajuste vale por cima do perfil de energia escolhido no sistema.
- Limita os picos do processador pelo calor: o limite contínuo mais 1 W para cada grau abaixo de 90 °C.
- A partir de 95 °C no processador ou na placa, põe as ventoinhas no máximo e reduz os watts do processador; em 98 °C, vai direto a 30 W. Só sai do corte depois de 10 segundos seguidos em 85 °C ou menos.
- Freia a placa em degraus de 150 MHz por segundo quando ela chega a 87 °C ou o processador chega a 98 °C. Com 98 °C na própria placa, vai direto a 900 MHz. A frequência volta aos poucos, com a placa em 85 °C ou menos.
- Limita a placa a 2.100 MHz. No notebook de teste, acima disso ela caía do barramento (Xid 79).
- Controla a luz do teclado: cor fixa, quatro zonas, respirar, espectro e arco-íris, com brilho e velocidade.
- Alterna entre automático e máximo pela tecla G.
- Mostra um ícone na bandeja e avisa quando o modo ou a luz muda. Com `/usr/local/bin/dell-ui` instalado, o item "Abrir painel" (no topo do menu) e o clique esquerdo no ícone abrem a janela, ou trazem para a frente a que já está aberta; o menu fica no clique direito. Sem a janela, o item não aparece e o clique esquerdo abre o menu. A bandeja checa isso ao subir: depois de instalar a janela, rode `systemctl --user restart dell-bandeja`.
- Tem uma janela com temperaturas, modos, cores, brilho, velocidade, curva da ventoinha e perfis. A cor muda com o modo: azul no silêncio, roxo no automático e verde no G-Mode.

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

O `dell-avisos` mostra um aviso com ícone, título e uma linha de texto quando o modo, a luz ou o perfil mudam; os ícones ficam em `/usr/local/share/dell-controller/avisos`.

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
dell curva padrao                             # curva da ventoinha no automático: padrao ou silenciosa
dell curva 50:0 65:40 75:110 82:200 86:255    # livre: de 2 a 6 pontos temperatura:reforço
dell limite max 85                            # watts máximos do processador no G-Mode (ou auto), de 30 a 130
dell frequencia auto 87                       # teto da frequência no Auto (ou max), de 50 a 100%
dell perfil salvar noite                      # grava modo, luz, brilho, velocidade, bateria e curva; mesmo nome substitui
dell perfil usar noite                        # aplica tudo de uma vez e retoma a luz se estava suspensa
dell perfil apagar noite
dell perfil lista                             # nomes em ordem alfabética, separados por vírgula, ou "-"
```

As velocidades salvas aparecem depois das três prontas no menu da bandeja e sobrevivem a reinício. Salvar e esquecer só existem pelo comando e pela tela.

`suspender` só baixa o brilho do teclado a 0, sem regravar o efeito, e `retomar` devolve o brilho escolhido. A suspensão não é gravada: um reinício do serviço volta com a luz escolhida. Suspender duas vezes ou retomar sem suspender não muda nada. Mudar a luz, o brilho ou a velocidade, ou apertar a tecla da luz, também retoma. Sem nenhuma luz escolhida, o serviço não mexe no teclado.

`bateria` vale só fora da tomada e é gravado: `igual` usa as mesmas cores da tomada, `meio` (padrão) reduz as cores fixas, em zonas e de respirar à metade, e `apagada` apaga o teclado. Espectro e arco-íris sempre mantiveram as cores da tomada na bateria, então para eles `igual` e `meio` não mudam nada.

### Curva da ventoinha

No modo automático, o reforço das ventoinhas (0 a 255) segue uma curva sobre o maior valor entre as temperaturas do processador e da placa, com interpolação entre os pontos. Abaixo do primeiro ponto vale o reforço dele; acima do último, 255. A curva é gravada em `/var/lib/dell-controller/estado` e o `dell` mostra `curva=padrao`, `curva=silenciosa` ou os pontos, como `curva=50:0,65:40,75:110,82:200,86:255` (se os pontos forem os de uma pronta, mostra o nome).

| Curva | Pontos (temperatura:reforço) |
|---|---|
| `padrao` (inicial) | 50:0 60:60 70:130 80:210 86:255 |
| `silenciosa` | 55:0 65:30 75:90 82:190 86:255 |

Uma curva livre precisa de 2 a 6 pontos, e o serviço recusa com `erro: ...` dizendo o ponto que falhou, sem mudar nada, se:

- uma temperatura sair de 30 a 86 °C ou não for maior que a do ponto anterior;
- um reforço sair de 0 a 255 ou for menor que o do ponto anterior;
- o último ponto não tiver reforço 255;
- a curva ficar abaixo do **piso de segurança**, conferido na curva já interpolada em cada grau inteiro: reforço 60 ou mais a partir de 75 °C, 150 ou mais a partir de 80 °C e 255 a partir de 86 °C.

Exemplo: `dell curva 50:0 75:60 80:150 86:255` passa, no limite do piso, mas `dell curva 50:0 74:0 86:255` não, porque a interpolação dá 21 a 75 °C. A mesma validação vale ao ler o arquivo: arquivo antigo, sem `curva`, ou com valor inválido usa a `padrao` e registra o motivo no journal.

Não mudam com a curva: o corte de 95 °C, a proteção sem leitura de temperatura, o G-Mode, o Silêncio, a descida de no máximo 6 por segundo e o limite de watts. A bandeja tem o submenu "Curva da ventoinha" com Padrão e Silenciosa; uma curva livre não marca nenhuma. A janela tem os botões Padrão e Silenciosa no cartão das ventoinhas, com o gráfico dos pontos da curva marcada; no Silêncio e no G-Mode a curva continua escolhível ("Vale no modo Auto"). Uma curva livre aparece como "Livre" marcada e só se muda pelo comando.

Perfis têm de 1 a 20 caracteres entre `a-z`, `0-9`, `-` e `_` (só `-` não vale), até 10, e ficam em `/var/lib/dell-controller/perfis`. Um perfil não guarda a lista de velocidades salvas nem a suspensão. Perfil gravado sem curva continua valendo e usa a `padrao`. O `dell` mostra `perfil` (o primeiro, em ordem alfabética, cujos valores, curva incluída, são iguais ao estado atual, ou `-`) e `perfis`. Perfil estragado no arquivo é ignorado e registrado no journal. A bandeja ganha o submenu "Perfis" quando há algum.

Na janela, o cartão de perfis tem uma linha por perfil, com o atual marcado (clicar nela aplica), e um "Apagar" em cada uma que vira "Confirmar" no próprio botão antes de apagar. Abaixo ficam o campo de nome e o botão "Salvar perfil", que vira "Substituir" quando o nome já existe. A janela troca maiúscula por minúscula e espaço por `-`; o serviço continua sendo quem recusa o que não vale. Se o serviço for antigo e o `dell` não trouxer `curva` ou `perfis`, a seção correspondente não aparece.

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
