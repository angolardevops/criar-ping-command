# criar-ping-command

[![CI](https://github.com/angolardevops/criar-ping-command/actions/workflows/ci.yml/badge.svg)](https://github.com/angolardevops/criar-ping-command/actions/workflows/ci.yml)

O comando `ping` escrito em Rust: envia pedidos ICMP echo a um host e mostra quanto tempo cada resposta demora a voltar,
com o resumo no fim, como o `ping` do sistema.

```console
$ ping one.one.one.one 2
PING one.one.one.one (1.1.1.1): 56 data bytes
64 bytes from 1.1.1.1: icmp_seq=0 ttl=53 time=25.891 ms
64 bytes from 1.1.1.1: icmp_seq=1 ttl=53 time=25.973 ms

--- one.one.one.one ping statistics ---
2 packets transmitted, 2 packets received, 0.0% packet loss
round-trip min/avg/max = 25.891/25.932/25.973 ms
```

## Compilar

Precisa do [Rust](https://www.rust-lang.org/tools/install) (o `cargo`).

```bash
cargo build --release
```

O executável fica em `target/release/ping`.

## Usar

```bash
ping <host> [count] [timeout]
```

| Argumento | O que é | Por omissão |
|---|---|---|
| `host` | o endereço IPv4 ou o nome do host | obrigatório |
| `count` | quantos pedidos enviar | 1 |
| `timeout` | quantos segundos esperar por cada resposta | 5 |

Por exemplo, três pedidos ao `one.one.one.one`, a esperar até 2 segundos por cada resposta:

```bash
ping one.one.one.one 3 2
```

`ping --help` (ou `-h`) mostra esta ajuda no terminal e sai com `0`.

Entre dois pedidos espera um segundo. Um pedido sem resposta a tempo mostra `Request timeout for icmp_seq N` e o
programa passa ao seguinte.

### Código de saída

| Código | Quando |
|---|---|
| `0` | pelo menos um pedido teve resposta, ou pediu-se a ajuda |
| `2` | nenhum pedido teve resposta |
| `1` | um erro: argumentos em falta ou inválidos, o host não existe, ou o socket ICMP não abriu |

## Como funciona

- O host resolve-se para o primeiro endereço IPv4 (`ToSocketAddrs`).
- Cada pedido é um ICMP echo request (tipo 8) com 56 bytes de dados, o número de sequência e o checksum da RFC 1071.
- O envio usa um socket ICMP **sem privilégios** (`SOCK_DGRAM` + `IPPROTO_ICMP`, pela biblioteca
  [`socket2`](https://crates.io/crates/socket2)), por isso não precisa de `sudo`.
- O tempo de ida e volta mede-se desde o envio até à resposta com o mesmo número de sequência; as respostas de outro
  host ou de outro pedido são ignoradas.
- O TTL mostra-se quando o sistema entrega o cabeçalho IP com a resposta (o macOS entrega; o Linux não).

## Sistemas

- **macOS:** funciona sem configuração.
- **Linux:** o socket ICMP sem privilégios só abre se o grupo do utilizador estiver em `net.ipv4.ping_group_range`.
  Para ver e, se for preciso, alargar:

  ```bash
  sysctl net.ipv4.ping_group_range
  sudo sysctl -w net.ipv4.ping_group_range="0 2147483647"
  ```

- Só IPv4, por agora.

## Testes

```bash
cargo test
```

Os testes cobrem o checksum, a leitura da resposta (com e sem cabeçalho IP), as estatísticas, um ping real ao
`127.0.0.1`, um host que não existe e o programa compilado: argumentos, ajuda, mensagens e códigos de saída.

## Licença

[MIT](LICENSE).
