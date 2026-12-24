//! The storage tests against PostgreSQL, MySQL and MariaDB, each in a fresh Docker container.

use std::process::Command;

/// (variable with the port, port, image)
const SERVERS: &[(&str, u16, &str)] = &[
    ("POWERCON_TEST_POSTGRES", 25432, "postgres:18-alpine"),
    ("POWERCON_TEST_MYSQL", 23306, "mysql:8.4"),
    ("POWERCON_TEST_MARIADB", 23307, "mariadb:11.8"),
];

/// A random password on the first line, then the key of a certificate for "localhost" and the certificate as PEM. The
/// MariaDB image has openssl.
const SECRETS: &str = "openssl rand -hex 16 && openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 \
    -subj /CN=localhost -addext subjectAltName=DNS:localhost -addext basicConstraints=critical,CA:FALSE \
    -keyout - -out - 2>/dev/null";

const POSTGRES: &str = "printf %s \"$POWERCON_PEM\" > /tmp/server.pem && chown postgres /tmp/server.pem && \
    chmod 600 /tmp/server.pem && exec docker-entrypoint.sh postgres -c ssl=on \
    -c ssl_cert_file=/tmp/server.pem -c ssl_key_file=/tmp/server.pem";

fn docker(args: &[&str], secrets: &[(&str, &str)]) -> Result<String, String> {
    let out =
        Command::new("docker").args(args).envs(secrets.iter().copied()).output().map_err(|e| format!("docker: {e}"))?;
    if !out.status.success() {
        return Err(format!("docker {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn name(port: u16) -> String {
    format!("powercon-test-{port}")
}

fn remove() {
    for (_, port, _) in SERVERS {
        // Fails when there is none.
        let _ = docker(&["rm", "--force", "--volumes", &name(*port)], &[]);
    }
}

pub fn check() -> Result<(), String> {
    eprintln!("== databases");
    remove();
    let result = run();
    remove();
    result
}

fn run() -> Result<(), String> {
    let secrets = docker(&["run", "--rm", "--entrypoint", "sh", "mariadb:11.8", "-c", SECRETS], &[])?;
    let (password, pem) = secrets.split_once('\n').ok_or("openssl made no password")?;
    // Only the certificate, the key stays off the disk.
    let certificate =
        pem.find("-----BEGIN CERTIFICATE").and_then(|at| pem.get(at..)).ok_or("openssl made no certificate")?;
    let target = crate::target();
    std::fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
    let file = target.join("xtask-databases.pem");
    std::fs::write(&file, certificate).map_err(|e| format!("{}: {e}", file.display()))?;

    let mut test = crate::cargo();
    for (variable, port, image) in SERVERS {
        let (name, publish) = (name(*port), format!("127.0.0.1:{port}:{}", if *port == 25432 { 5432 } else { 3306 }));
        let mut args = vec!["run", "--detach", "--name", &name, "--publish", &publish];
        // Only the names: the values come from the environment, not from the process list.
        for variable in [
            "POSTGRES_USER",
            "POSTGRES_PASSWORD",
            "MYSQL_DATABASE",
            "MYSQL_USER",
            "MYSQL_PASSWORD",
            "MYSQL_RANDOM_ROOT_PASSWORD",
            "POWERCON_PEM",
        ] {
            args.extend(["--env", variable]);
        }
        args.push(image);
        if image.starts_with("postgres") {
            args.extend(["sh", "-c", POSTGRES]);
        } else {
            // Less than powerCon needs for a read: the tests see whether it asks for more itself.
            args.push("--transaction-isolation=READ-COMMITTED");
        }
        eprintln!("== {image} on port {port}");
        docker(
            &args,
            &[
                ("POSTGRES_USER", "powercon"),
                ("POSTGRES_PASSWORD", password),
                ("MYSQL_DATABASE", "powercon"),
                ("MYSQL_USER", "powercon"),
                ("MYSQL_PASSWORD", password),
                ("MYSQL_RANDOM_ROOT_PASSWORD", "yes"),
                ("POWERCON_PEM", pem),
            ],
        )?;
        test.env(variable, port.to_string());
    }
    let st = test
        .args(["test", "-p", "powercon-store", "--quiet", "--", "--include-ignored"])
        .env("POWERCON_TEST_PASSWORD", password)
        // The certificates the tests trust.
        .env("SSL_CERT_FILE", &file)
        .status()
        .map_err(|e| format!("test: {e}"))?;
    if st.success() { Ok(()) } else { Err(format!("the storage tests failed ({st})")) }
}
