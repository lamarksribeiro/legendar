<div align="center">

<img src="assets/icons/legendar.svg" width="96" alt="">

# Legendar

**Um player de vídeo minimalista que escreve e traduz legendas enquanto você assiste.**<br>
Tudo roda no seu computador. Sem conta, sem nuvem, sem placa de vídeo.

[Página](https://legendar.fracta.online) · [English](README.md)

<img src="docs/images/player.jpg" alt="Legendar tocando um filme em inglês com legendas em português">

</div>

Abra um filme, um clipe ou um link. O Legendar ouve adiante do ponto em que você está, descobre o idioma falado e mostra legendas no idioma que você escolheu. Em geral, antes da primeira fala.

## O que ele faz

- **Legendas em 36 idiomas** para vídeos falados em 72, com detecção automática do idioma falado.
- **Rápido.** Modelos pequenos escrevem o que é falado: um filme de 12 minutos é ouvido e traduzido em 5 segundos em um Ryzen 7 de mesa.
- **Entende música também.** Ele percebe que o vídeo é uma música e, em computadores com 8 threads e 8 GB de memória, passa para um modelo maior, que entende canto.
- **Privado.** O áudio nunca sai da sua máquina. A rede só é usada para baixar os modelos de idioma e os vídeos que você abrir dela.
- **Arquivos e links**: tudo o que o mpv toca, transmissões HLS e páginas como o YouTube, com o [yt-dlp](https://github.com/yt-dlp/yt-dlp).
- **Respeita legendas boas.** Se o vídeo já traz legendas no seu idioma, são elas que aparecem. As geradas ficam a um clique.
- **O que se espera de um player**: faixas de áudio, capítulos, velocidade, tamanho, altura e atraso da legenda, capturas de tela, continuar de onde parou.
- **Salva em `.srt`**, pelo menu ou pela linha de comando, sem abrir janela.

## Instalação

O Legendar roda em **Windows 10 e 11** e em **Linux**, em processadores x86 de 64 bits.

### Windows

Baixe o `Legendar-Setup` da [última versão](https://github.com/lamarksribeiro/legendar/releases/latest) e abra. Tudo de que ele precisa vem junto, e não pede administrador.

O instalador ainda não é assinado. Por isso, quando vem do navegador, o Windows pode mostrar “O Windows protegeu o computador”: escolha *Mais informações* e depois *Executar assim mesmo*. O arquivo `.sha256` ao lado serve para conferir o download antes.

### Linux

Roda em Wayland e X11, e precisa de `mpv` e `ffmpeg`; o `yt-dlp` é opcional.

```sh
# 1. Arch                      # Debian, Ubuntu                 # Fedora (RPM Fusion para o ffmpeg completo)
sudo pacman -S mpv ffmpeg      # sudo apt install mpv ffmpeg    # sudo dnf install mpv ffmpeg

# 2. Legendar, em ~/.local
curl -LO https://github.com/lamarksribeiro/legendar/releases/latest/download/legendar-x86_64-linux.tar.gz
tar xf legendar-x86_64-linux.tar.gz
./legendar-x86_64-linux/install.sh
```

Para remover: `./legendar-x86_64-linux/install.sh --uninstall`. Para Arch há também um [PKGBUILD](packaging/arch/PKGBUILD).

No primeiro uso de cada idioma os modelos são baixados: de 240 a 340 MB para traduzir, e, para ouvir, 814 MB uma única vez para [24 deles](README.md#how-good-is-it), ou cerca de 35 MB cada para os outros e em computadores mais leves.

## Uso

Abra o Legendar pelo menu de aplicativos e solte um vídeo nele, ou:

```sh
legendar filme.mkv
legendar --to pt-BR https://exemplo.com/stream/master.m3u8
legendar --to pt-BR --export filme.pt-BR.srt filme.mkv   # sem janela, só o arquivo de legenda
legendar --from ja --to pt-BR filme.mkv                  # quando preferir não depender da detecção
legendar --precise filme.mkv                             # o modelo maior, seja o que for; --fast para os pequenos
legendar --languages
```

O idioma escolhido fica guardado. A linha âmbar fina sob a barra de progresso mostra até onde as legendas estão prontas. Se você começar antes disso, o vídeo espera um instante; aperte <kbd>Espaço</kbd> para tocar assim mesmo.

| Tecla | | Tecla | |
|---|---|---|---|
| <kbd>Espaço</kbd> | tocar, pausar | <kbd>S</kbd> | menu de legendas |
| <kbd>←</kbd> <kbd>→</kbd> | 5 segundos (<kbd>Shift</kbd>: 1 minuto) | <kbd>C</kbd> | liga e desliga a legenda |
| <kbd>J</kbd> <kbd>L</kbd> | 10 segundos | <kbd>A</kbd> | menu de áudio |
| <kbd>↑</kbd> <kbd>↓</kbd>, roda | volume | <kbd>O</kbd> | menu de ajustes |
| <kbd>M</kbd> | mudo | <kbd>+</kbd> <kbd>-</kbd> | tamanho da legenda |
| <kbd>F</kbd>, clique duplo | tela cheia | <kbd>Z</kbd> <kbd>X</kbd> | atraso da legenda |
| <kbd>[</kbd> <kbd>]</kbd> | velocidade (<kbd>Backspace</kbd>: normal) | <kbd>Ctrl</kbd> <kbd>S</kbd> | salvar as legendas em `.srt` |
| <kbd>,</kbd> <kbd>.</kbd> | quadro a quadro | <kbd>Shift</kbd> <kbd>S</kbd> | captura de tela |
| <kbd>PgUp</kbd> <kbd>PgDn</kbd> | capítulos | <kbd>Ctrl</kbd> <kbd>O</kbd> / <kbd>V</kbd> | abrir arquivo / colar link |

*Precisão*, no menu de legendas, é *Automática*: músicas usam o modelo maior, onde o computador dá conta, e todo o resto usa os pequenos. *Alta* usa sempre o maior e *Rápida*, nunca.

## Qualidade

Boa para acompanhar um filme, não para substituir um tradutor. Espere erros em nomes, músicas, gírias, vozes sobrepostas e cenas barulhentas. De inglês para português, espanhol, francês e italiano há um modelo dedicado a cada par; as outras combinações usam um modelo universal, mais fraco. As medições estão no [README em inglês](README.md#how-good-is-it).

## Limitações

- Ainda não há versão para macOS.
- Transmissões ao vivo não são suportadas: o Legendar precisa ouvir um pouco do futuro.
- Pular para um trecho que ainda não foi ouvido leva alguns segundos: na precisão alta, o Legendar vai direto para lá; com os modelos pequenos, chega lá desde o começo.
- Vídeos com DRM (Netflix, Prime Video, Disney+…) não abrem.
- HDR aparece como SDR em Wayland com placa NVIDIA, para evitar [uma queda](https://github.com/mpv-player/mpv/issues/18868).
- Não identifica quem fala nem descreve sons.

## Mais

[Configuração e compilação](README.md#configuration) · [Como funciona](docs/architecture.md) · [Como contribuir](CONTRIBUTING.md) · [Histórico](CHANGELOG.md) · [Licenças de terceiros](THIRD_PARTY.md)

Imagens: *Tears of Steel*, (CC) Blender Foundation, [mango.blender.org](https://mango.blender.org).
