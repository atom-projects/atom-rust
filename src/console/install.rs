use laravel::console::{Console, command};
use laravel::process;

use crate::actions::installation;
use crate::config::frontend::Frontend;

/// Prepare the database and print the link to the web installer.
#[command("install")]
pub async fn install(console: &mut Console) -> laravel::Result<u8> {
    let binary = std::env::current_exe()?;

    console.step("Running the migrations...");
    if !process::run([binary.as_os_str(), "migrate".as_ref(), "--force".as_ref()])
        .await?
        .successful()
    {
        console.error("The migrations failed. Run `migrate --force` to see why.");

        return Ok(1);
    }

    if installation::is_complete().await? {
        console.line("This hotel is already installed.");

        return Ok(0);
    }

    console.step("Adding the default content...");
    if !process::run([binary.as_os_str(), "db:seed".as_ref(), "--force".as_ref()])
        .await?
        .successful()
    {
        console.error("Seeding failed. Run `db:seed --force` to see why.");

        return Ok(1);
    }

    let code = installation::new_setup_code().await?;
    let site = laravel::config().section::<Frontend>().origin();
    console.success("The database is ready.");
    console.line("Open this link to finish the setup in your browser:");
    console.line(format!("{site}/install/?code={code}"));

    Ok(0)
}
