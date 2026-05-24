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
}
```

#### Response

No response body. The server will execute the command specified in the request
body with the extra arguments without waiting for the command to stop.

## Supported Platforms

- Windows
    - This is the primary platform for post2exec, as this program is intended to
      accept POST requests from WSL and execute Windows commands.

## License

Apache License 2.0
