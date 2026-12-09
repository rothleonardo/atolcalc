# atolcalc

Calculadora científica rápida para Wayland, feita em Rust com
[Slint](https://slint.dev). Foi feita para o desktop Atol, mas roda em qualquer
compositor Wayland e não depende do GNOME, do KDE nem do Atol.

[Read in English](README.md) · [Como contribuir](CONTRIBUTING.md) (em inglês)

![A calculadora mostrando 200+10% = 220](assets/screenshots/calculator.png)

- **Exata onde importa.** Os números têm 256 bits (cerca de 77 dígitos), então
  `0,1 + 0,2` dá `0,3` e `1/3*3` dá `1`.
- **Resultado enquanto você digita**, a cada tecla.
- **Funções científicas:** trigonometria em graus, radianos ou grados;
  logaritmos, raízes e fatorial; constantes físicas; variáveis, `ans` e memória.
- **Modo programador:** HEX, DEC, OCT e BIN lado a lado; palavras de 8 a 64
  bits, com ou sem sinal; operadores de bits e teclado de bits.
- **Conversor:** 12 categorias de unidades e moedas com a cotação do Banco
  Central Europeu.
- **Histórico** que fica salvo, **tema claro e escuro** e uso completo pelo
  **teclado**.
- Interface em **português e inglês**.

As imagens mostram a interface em inglês. Em português os textos são
traduzidos e a vírgula é o separador decimal.

## Sumário

- [Instalação](#instalação)
- [A calculadora](#a-calculadora)
- [O que se pode digitar](#o-que-se-pode-digitar)
- [Modo programador](#modo-programador)
- [Conversor](#conversor)
- [Histórico e memória](#histórico-e-memória)
- [Ajustes](#ajustes)
- [Atalhos de teclado](#atalhos-de-teclado)
- [Arquivos e privacidade](#arquivos-e-privacidade)
- [Problemas comuns](#problemas-comuns)
- [Licença](#licença)

## Instalação

### Baixar um release

Rode no terminal:

```sh
curl -fsSL https://github.com/rothleonardo/atolcalc/releases/latest/download/install.sh | sh
```

O script escolhe a versão da sua máquina (`x86_64` ou `aarch64`), confere a
soma SHA-256 e instala em `~/.local`. Depois o atolcalc aparece no lançador
de aplicativos. Ele precisa de uma sessão Wayland, do `fontconfig` e do
`libxkbcommon`, que quase todo desktop já tem. Para atualizar, rode o mesmo
comando de novo.

Para desinstalar (histórico e configurações são mantidos):

```sh
curl -fsSL https://github.com/rothleonardo/atolcalc/releases/latest/download/install.sh | sh -s -- --uninstall
```

Para ler o script antes de rodar, abra o [install.sh](install.sh). Duas
variáveis mudam o que ele faz: `ATOLCALC_VERSION=0.1.0` instala esse release,
e `ATOLCALC_PREFIX=/outra/pasta` instala fora de `~/.local`.

Cada [release](https://github.com/rothleonardo/atolcalc/releases) também traz
os arquivos `.tar.gz`, que podem ser extraídos à mão num prefixo como
`~/.local` com `tar -xzf <arquivo> -C ~/.local --strip-components=1`.

### Compilar do código-fonte

Você precisa de:

- Rust estável, versão 1.89 ou mais nova ([rustup](https://rustup.rs)).
- Os arquivos de desenvolvimento do `fontconfig` e do `libxkbcommon`, e o
  `pkg-config`.
- Uma sessão Wayland com drivers OpenGL (EGL), que todo desktop com Mesa ou
  driver proprietário tem.

| Sistema | Pacotes |
|---|---|
| Arch Linux | `sudo pacman -S --needed rust fontconfig libxkbcommon pkgconf` |
| Debian, Ubuntu | `sudo apt install libfontconfig1-dev libxkbcommon-dev pkg-config` |
| Fedora | `sudo dnf install fontconfig-devel libxkbcommon-devel pkgconf-pkg-config` |

No Debian, Ubuntu e Fedora, instale o Rust pelo rustup: o do sistema pode ser
mais antigo que o 1.89.

Depois compile e instale:

```sh
git clone https://github.com/rothleonardo/atolcalc.git
cd atolcalc
cargo install --path app
install -Dm644 data/atolcalc.desktop ~/.local/share/applications/atolcalc.desktop
mkdir -p ~/.local/share/icons && cp -r data/icons/hicolor ~/.local/share/icons/
```

O `cargo install` coloca o programa em `~/.cargo/bin`, que precisa estar no
seu `PATH`. Os dois últimos comandos põem o atolcalc e o ícone no lançador de aplicativos.

Para rodar sem instalar: `cargo run --release -p atolcalc`.

#### Atualizar

Na pasta clonada: `git pull` e de novo `cargo install --path app`.

#### Desinstalar

```sh
cargo uninstall atolcalc
rm ~/.local/share/applications/atolcalc.desktop
rm ~/.local/share/icons/hicolor/*/apps/atolcalc.*
# Opcional: histórico, cotações salvas e configurações.
rm -r ~/.local/share/atolcalc ~/.config/atolcalc
```

## A calculadora

Digite uma expressão ou clique nas teclas. O resultado aparece embaixo enquanto
você digita; **Enter** ou **=** confirma. O resultado passa a ser a expressão,
e dá para continuar a partir dele: depois de `1/3` **=**, digitar `*3` dá
exatamente `1`, porque a conta usa o valor completo, não os 12 dígitos da tela.

Uma expressão pela metade, como `12*`, não mostra resultado em vez de mostrar
erro. Aperte Enter para ver o que está errado.

O botão **Científica** (Ctrl+E) abre as teclas de funções. Numa janela larga
elas ficam ao lado do teclado; numa estreita elas o cobrem e fecham depois de
cada uso. O histórico e os ajustes fazem o mesmo: com menos de 640
pixels de largura, o painel cobre o teclado.

![Janela larga com funções, teclado e histórico](assets/screenshots/scientific.png)

### Como os resultados aparecem

- Com até o número de **dígitos significativos** dos ajustes (12 no
  início, de 1 a 50).
- Números inteiros de até 15 dígitos aparecem inteiros, qualquer que seja essa
  configuração.
- Números a partir de 10¹⁵, ou abaixo de 10⁻⁹, usam a notação com `e`:
  `1,5e-10`, `2,84625968092e35659`. Os ajustes podem forçar essa notação
  em todos os resultados.
- O resíduo de arredondamento é removido: `sin(180)` em graus dá `0`, não
  `1e-77`.

### Mensagens

| Mensagem | Causa |
|---|---|
| Erro de sintaxe | Algo que não dá para ler, como `2+*3` ou `1.234,56` |
| Expressão incompleta | A expressão acaba cedo demais, como `(2+3` |
| Nome desconhecido: x | Um nome que não é função, constante nem variável |
| Nome reservado: x | Tentativa de dar valor a uma função ou constante, como `pi = 3` |
| Divisão por zero | `1/0`, `0^-1`, `5 mod 0` |
| Fora do domínio da função | `sqrt(-1)`, `ln(0)`, `asin(2)`, `(-8)^(1/3)` |
| Número grande demais | Um resultado acima de cerca de 10³⁶⁰⁰⁰, ou fatorial acima de 10000 |

## O que se pode digitar

### Números e operadores

| Entrada | Significado |
|---|---|
| `+ - * / ^`, também `× ÷ −` | operações e potência |
| `2x3` | depois de um número, `x` também é vezes |
| `7 mod 3` | resto, com o sinal do lado esquerdo: `-7 mod 3` dá `-1` |
| `5!` | fatorial, de inteiros de 0 a 10000 |
| `√2`, `√(1+3)` | raiz quadrada |
| `0,1` ou `0.1` | vírgula ou ponto decimal; separador de milhar não é aceito |
| `2e3`, `1,5e-7` | notação com `e` (`2e` sozinho é 2 vezes a constante `e`) |
| `2pi`, `3(4+1)`, `(1+1)(2+2)` | multiplicação implícita |
| `root(8;3)`, `logb(8;2)` | os argumentos são separados por `;` |

Precedência, da maior para a menor: `!` e `%`; `^` (da direita: `2^3^2` é
`2^9`); os sinais `-`, `+` e `√`; depois `* / mod` e a multiplicação implícita;
depois `+ -`. Assim `-2^2` dá `-4` e `2^-1` dá `0,5`.

### Porcentagem

Segue a convenção das calculadoras de bolso:

| Entrada | Resultado | Por quê |
|---|---|---|
| `200 + 10%` | `220` | 10% de 200, somados |
| `200 - 10%` | `180` | 10% de 200, tirados |
| `200 + 10% + 10%` | `242` | cada passo vale sobre o total até ali |
| `200 * 10%` | `20` | nos outros casos `10%` é `0,1` |
| `200 / 10%` | `2000` | |
| `50%` | `0,5` | |
| `200 + 10% * 2` | `200,2` | a multiplicação vem antes, então `10%` é `0,1` |
| `200 + (10%)` | `200,1` | os parênteses fazem dele uma fração simples |

### Funções

Os nomes de funções podem ser escritos em maiúsculas ou minúsculas
(`SIN(30)` funciona).

| Funções | Observações |
|---|---|
| `sin cos tan` | na unidade de ângulo dos ajustes: graus no início |
| `asin acos atan` | resposta na unidade de ângulo dos ajustes |
| `sinh cosh tanh asinh acosh atanh` | hiperbólicas |
| `ln log log2 logb(x;b)` | natural, base 10, base 2, base b |
| `exp` | e elevado a x |
| `sqrt cbrt root(x;n)` | raiz quadrada, cúbica e n-ésima; raízes ímpares de negativos são reais: `root(-8;3)` dá `-2` |
| `abs round floor ceil` | `round` arredonda metades para longe do zero: `round(-2,5)` dá `-3` |

### Constantes

Os nomes de constantes diferenciam maiúsculas de minúsculas.

| Nome | Valor |
|---|---|
| `pi`, `tau`, `e`, `phi` | π, 2π, número de Euler, razão áurea |
| `c` | velocidade da luz, 299 792 458 m/s |
| `h` | constante de Planck, 6,62607015×10⁻³⁴ J·s |
| `G` | constante gravitacional, 6,67430×10⁻¹¹ m³/(kg·s²) |
| `g0` | gravidade padrão, 9,80665 m/s² |
| `qe` | carga elementar, 1,602176634×10⁻¹⁹ C |
| `NA` | constante de Avogadro, 6,02214076×10²³ 1/mol |
| `kB` | constante de Boltzmann, 1,380649×10⁻²³ J/K |
| `me` | massa do elétron, 9,1093837139×10⁻³¹ kg |
| `mp` | massa do próton, 1,67262192595×10⁻²⁷ kg |
| `R` | constante dos gases, 8,31446261815324 J/(mol·K) |

### Variáveis e `ans`

- `r = 5` guarda uma variável; depois `pi*r^2` a usa. Os nomes têm letras e
  números, começam com letra e diferenciam maiúsculas de minúsculas. As
  variáveis duram até o programa fechar.
- `ans` é o último resultado, com todos os dígitos.
- Nomes de funções e constantes, `ans` e `mod` não podem ser variáveis.

## Modo programador

Abra com o botão **Programador** ou Ctrl+P. Cada modo guarda a sua própria
expressão, então dá para trocar e voltar.

![Modo programador em hexadecimal, 16 bits com sinal](assets/screenshots/programmer.png)

- O valor aparece em **HEX, DEC, OCT e BIN** ao mesmo tempo, com o caractere
  embaixo quando existe (`'Z'` para 90).
- **Clique numa linha** para usar aquela base na entrada. O que você digitou é
  convertido, nunca relido: `10+5` em DEC vira `A+5` em HEX.
- Números sem prefixo são lidos na base da entrada. `0x` e `0o` sempre
  funcionam; `0b` funciona fora do HEX, onde `B` é um dígito.
- A **palavra** tem 8, 16, 32 ou 64 bits, **com sinal** ou sem. A aritmética dá
  a volta como num processador: em 8 bits com sinal, `127 + 1` dá `-128`.
  Trocar a palavra corta um valor sozinho para o novo tamanho.
- O número precisa caber na palavra: em 8 bits sem sinal, `256` é grande
  demais. Em 8 bits com sinal, `0xFF` é `-1`.
- Operadores, da menor para a maior precedência: `or` (`|`), `xor`,
  `and` (`&`), `<<` `>>`, `+ -`, `* / mod` e os unários `-`, `~` e `not`.
- `>>` mantém o sinal em palavras com sinal. A divisão trunca em direção ao
  zero.
- `'A'` é o código de um caractere. Não há frações, potências nem porcentagem
  neste modo.
- **Bits** abre um teclado com uma tecla por bit: clique num bit para invertê-lo.

## Conversor

Abra com o botão **Conversor** ou Ctrl+U. Escolha a categoria e as duas
unidades com os botões ou pelo teclado (Ctrl+K, Ctrl+F, Ctrl+T, depois as setas
e Enter); ⇄ ou Ctrl+I inverte as unidades. Cada categoria lembra as suas.

O valor pode ser uma conta, como `12*2,54`. Enter põe a conversão no histórico
(`10 km → mi`) e deixa o valor na tela.

![Conversão de quilômetros para milhas](assets/screenshots/converter.png)

| Categoria | Unidades |
|---|---|
| Comprimento | mm, cm, m, km, in, ft, yd, mi, nmi |
| Massa | mg, g, kg, t, oz, lb, st |
| Volume | mL, L, m³, tsp, tbsp, cup, fl oz, gal US, gal UK (medidas de cozinha dos EUA) |
| Área | cm², m², ha, km², in², ft², ac, mi² |
| Temperatura | °C, °F, K |
| Tempo | ms, s, min, h, d, wk, mo, yr (o ano tem 365,25 dias; o mês é 1/12 dele) |
| Velocidade | m/s, km/h, mph, kn, ft/s |
| Dados | bit, B, kB, MB, GB, TB, KiB, MiB, GiB, TiB, Mbit, Gbit |
| Energia | J, kJ, cal, kcal, Wh, kWh, eV, BTU (caloria termoquímica, BTU internacional) |
| Potência | W, kW, MW, hp (mecânico), cv |
| Pressão | Pa, kPa, MPa, bar, atm, psi, mmHg, inHg |
| Ângulo | rad, °, grad, rev |
| Moeda | cerca de 30 moedas (veja abaixo) |

Os fatores são as definições exatas (a polegada é exatamente 0,0254 m),
escritos como frações quando preciso, então as conversões não acumulam erro.

### Cotações

As cotações são as de referência do Banco Central Europeu, publicadas uma vez
por dia útil e servidas pelo [Frankfurter](https://frankfurter.dev).

- O atolcalc só usa a rede quando a categoria de moedas aparece na tela: uma
  vez por execução, e de novo quando você aperta ↻.
- A última cotação fica salva com a data e é usada sem internet. A barra sob as
  unidades diz qual cotação está em uso, ou que nenhuma pôde ser baixada.
- Sem cotação salva, as listas de moedas ficam vazias; abrir uma delas tenta
  baixar de novo.

## Histórico e memória

O **histórico** (↺ ou Ctrl+H) lista as últimas 200 contas, da mais nova para a
mais antiga, e continua lá depois de fechar o programa. Clique numa entrada
para inserir o resultado no cursor; um resultado negativo entra entre
parênteses quando há outro texto. Os dígitos inseridos valem o valor completo:
inserir `0,142857142857` de `1/7` e multiplicar por 7 dá exatamente `1`.
"Limpar histórico" apaga a lista.

- As entradas do modo programador ficam em decimal, marcadas com `DEC:`. No
  modo programador, uma entrada que não é um inteiro que cabe na palavra não
  insere nada.
- A mesma conta duas vezes seguidas fica uma vez só.
- Várias janelas abertas dividem o histórico sem perder entradas.

A **memória** fica nas teclas científicas: **M+** soma o valor da expressão à
memória, **M−** subtrai, **MR** insere a memória (também com o valor completo)
e **MC** apaga. A memória dura até o programa fechar.

## Ajustes

Abra com o botão de ajustes (o ícone ao lado do histórico) ou Ctrl+,.

![Ajustes no tema claro](assets/screenshots/settings-light.png)

| Ajuste | Opções |
|---|---|
| Unidade de ângulo | DEG, RAD, GRAD (também nas teclas científicas) |
| Dígitos significativos | de 1 a 50 |
| Notação | Automático, ou Científica (com `e` em todos os resultados) |
| Tema | Automático, Claro, Escuro |

**Atalhos do teclado**, no fim, lista todas as teclas.

O idioma segue o sistema: português quando a primeira variável definida entre
`LC_ALL`, `LC_MESSAGES` e `LANG` começa com `pt`, inglês nos outros casos. Em
português a tecla decimal e os resultados usam vírgula. Ao digitar, `,` e `.`
são sempre aceitos.

### Tema

Com o tema em **Automático**, o atolcalc pega as cores da paleta do Atol em
`~/.cache/matugen/colors.json` e usa o próprio tema escuro se o arquivo não
existe. Qualquer shell pode gerar esse arquivo; é um JSON com cores `#RRGGBB`:

```json
{
  "surfaces": { "background": "#121010", "surface": "#1A1614", "surface_container": "#221D1B" },
  "text": { "foreground": "#F2ECE8", "foreground_muted": "#A89F9A", "on_accent": "#2A140A" },
  "accents": { "primary": "#91D5AD" },
  "semantic_ansi": { "red": "#F2766B" }
}
```

A paleta é lida quando o programa abre e quando o tema volta para Automático.

## Atalhos de teclado

| Tecla | Ação |
|---|---|
| Enter | calcular |
| Esc | fechar a lista, o painel ou as teclas científicas; sem nada aberto, limpar a expressão |
| Ctrl+C | copiar o resultado (ou o texto selecionado) |
| Ctrl+V | colar |
| Ctrl+E | teclas científicas |
| Ctrl+P | modo programador |
| Ctrl+U | conversor |
| Ctrl+H | histórico |
| Ctrl+, | ajustes |
| Ctrl+K | conversor: escolher a categoria |
| Ctrl+F, Ctrl+T | conversor: escolher a unidade de origem, de destino |
| ↑ ↓, Enter | andar numa lista aberta e escolher |
| Ctrl+I | conversor: inverter as unidades |

## Arquivos e privacidade

O atolcalc segue os diretórios XDG:

| Arquivo | Conteúdo |
|---|---|
| `~/.config/atolcalc/config.toml` | configurações, o último modo e as unidades do conversor |
| `~/.local/share/atolcalc/history.json` | o histórico |
| `~/.local/share/atolcalc/rates.json` | a última cotação e a data dela |
| `~/.local/share/atolcalc/history.lock` | deixa várias janelas gravarem uma de cada vez |

Um arquivo que não dá para interpretar é guardado como `.bak` (depois `.bak.1`,
`.bak.2`…) e um novo é começado. Um arquivo que não dá para ler, por exemplo
por causa das permissões, fica intocado e não é sobrescrito. No arquivo de
configurações, um valor sem sentido é ignorado e as outras configurações são
mantidas.

O arquivo de configurações pode ser editado à mão com o atolcalc fechado:

```toml
angle = "degrees"      # degrees, radians ou gradians
digits = 12            # de 1 a 50
scientific = false     # notação com e em todos os resultados
theme = "auto"         # auto, light ou dark
mode = "scientific"    # scientific, programmer ou converter: aberto ao iniciar
category = "length"    # categoria do conversor, ou "currency"
base = 10              # programador: 2, 8, 10 ou 16
word_bits = 64         # programador: 8, 16, 32 ou 64
signed = true

[pairs]                # unidades do conversor, por categoria
length = ["km", "mi"]
```

O único acesso à rede é o download das cotações descrito acima. O pedido é um
simples `GET https://api.frankfurter.dev/v1/latest` com o user agent
`atolcalc`, e não leva nada sobre você. A entrada nunca é executada como
código.

## Problemas comuns

- **O atolcalc fecha na hora com erro de plataforma.** Ele precisa de uma
  sessão Wayland; só X11 não é suportado. Confira se `WAYLAND_DISPLAY` está
  definido e se há drivers OpenGL instalados.
- **A compilação falha procurando `fontconfig` ou `xkbcommon`.** Instale os
  pacotes de desenvolvimento listados em [Instalação](#instalação).
- **"atolcalc: command not found".** Ponha `~/.cargo/bin` no seu `PATH`.
- **As moedas ficam vazias.** O primeiro download precisa de conexão; aperte ↻
  quando estiver online. Mensagens sobre arquivos e downloads aparecem no
  terminal quando o atolcalc é aberto por um.

## Licença

GPL-3.0 ou posterior. Veja [LICENSE](LICENSE).

O ícone de configurações é o "settings" dos
[Codicons](https://github.com/microsoft/vscode-codicons), da Microsoft, sob a
licença [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
