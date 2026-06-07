# post2exec

Spawn a process and execute a preconfigured command given a POST request.

## Usage

```bash
post2exec [--port <port>] [--config <config_file>] [--address <bound_address>]
```

## Configuration

The configuration file is a YAML file with the following structure:

```yaml
commands:
- name: "neovide"
  command: "neovide"
  args: ["--wsl", "--"]
- name: "open-url"
  command: "start"
  args: ["firefox"]
```

## API

### POST /execute

#### Request Body

```json
{
  "command": "open-url",
  "extra_args": ["https://www.example.com"]
  // Optional, default is 0. The server will wait for the command
  // to finish before responding for the specified number of seconds.
  "wait_in_seconds": 0
}
```

#### Response

No response body. The server will execute the command specified in the request
body with the extra arguments without waiting for the command to stop (if
`"wait_in_seconds"` is `0`).

## Supported Platforms

- Windows
    - This is the primary platform for post2exec, as this program is intended to
      accept POST requests from WSL and execute Windows commands.

## License

Apache License 2.0
