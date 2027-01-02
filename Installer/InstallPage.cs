using System.IO.Compression;
using System.Reflection;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Configuration;

namespace Installer
{
    public partial class InstallPage : UserControl, IWizardPage
    {
        private readonly MainForm mf;
        private readonly InstallerContext ctx;

        public string Title => "Installing";
        public string Description => "AfterDesk is installing...";
        public ButtonLayout ButtonLayout => ButtonLayout.BackNext;

        public bool CanButtonRight() => false;
        public bool CanButtonLeft() => false;
        public void OnEnterPage()
        {
            BeginInstall();
        }
        public void OnLeavePage() { }

        public InstallPage(MainForm mf, InstallerContext ctx)
        {
            this.mf = mf;
            this.ctx = ctx;
            InitializeComponent();
        }

        private void BeginInstall()
        {
            // Each step reports its own error; the installer is closing after a failure.
            if (!RemoveOldAssets() || !ExtractInstallerFiles() || !ExtractRPAs())
            {
                return;
            }
            DownloadChessNetworks();
            DownloadOutfits();
            CreateShortcuts();
            mf.NextPage();
        }

        /// <summary>
        /// Deletes the game assets of an earlier install, before anything is changed. Files an
        /// older installer moved there may only be removable as administrator (see
        /// <see cref="FolderMove"/>); then this offers to restart as administrator.
        /// </summary>
        private bool RemoveOldAssets()
        {
            string assetsFolder = Path.Combine(ctx.installPath, "assets");
            if (!Directory.Exists(assetsFolder))
            {
                return true;
            }
            installStatusLabel.Text = "Removing old game assets...";
            Application.DoEvents();
            try
            {
                // Outfits the user added are put back after the game's files.
                GameAssets.KeepOutfits(assetsFolder, Path.Combine(ctx.installPath, "kept-outfits"));
                Directory.Delete(assetsFolder, true);
                return true;
            }
            catch (UnauthorizedAccessException ex)
            {
                // The options page takes the folder AfterDesk is installed in, not the
                // AfterDesk folder itself.
                string problem = $"The game assets from an earlier install can't be replaced without administrator permission:\r\n{assetsFolder}\r\n\r\n({ex.Message})";
                bool restarted = Elevation.OfferRestart(problem, ctx.ToArgs(InstallerContext.OptionsPage, installFolder: Path.GetDirectoryName(ctx.installPath)));
                if (!restarted)
                {
                    MessageBox.Show("Nothing was installed.", "Installation Stopped", MessageBoxButtons.OK, MessageBoxIcon.Information);
                    Application.Exit();
                }
                return false;
            }
            catch (Exception ex)
            {
                MessageBox.Show("An error occurred while removing the old game assets: " + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                Application.Exit();
                return false;
            }
        }

        private bool ExtractInstallerFiles()
        {
            installStatusLabel.Text = "Extracting files...";
            try
            {
                var assembly = Assembly.GetExecutingAssembly();
                string resourceName = InstallerResources.payloadZipResourceName;

                using Stream? stream = assembly.GetManifestResourceStream(resourceName);
                if (stream == null)
                {
                    throw new FileNotFoundException("Could not find embedded resource", resourceName);
                }

                using ZipArchive archive = new(stream);

                installProgress.Maximum = archive.Entries.Count;
                installProgress.Value = 0;

                int currentEntry = 0;
                foreach (ZipArchiveEntry entry in archive.Entries)
                {
                    installStatusLabel.Text = "Extracting: " + entry.FullName;
                    string destinationPath = Path.GetFullPath(Path.Combine(ctx.installPath, entry.FullName));
                    // Ensure the destination directory exists
                    string destinationDir = Path.GetDirectoryName(destinationPath)!;
                    if (!Directory.Exists(destinationDir))
                    {
                        Directory.CreateDirectory(destinationDir);
                    }
                    if (!string.IsNullOrEmpty(entry.Name))
                    {
                        // Extract the file
                        entry.ExtractToFile(destinationPath, overwrite: true);
                    }

                    currentEntry++;
                    installProgress.Value = currentEntry;
                    Application.DoEvents();
                }
                return true;
            }
            catch (Exception ex)
            {
                MessageBox.Show("An error occurred while extracting files: " + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                Application.Exit();
                return false;
            }
        }

        private bool ExtractRPAs()
        {
            installStatusLabel.Text = "Extracting game assets...";
            installProgress.Maximum = AssetsPage.RequiredRpas.Length;
            installProgress.Value = 0;
            try
            {
                string assetsFolder = Path.Combine(ctx.installPath, "assets");
                GameAssets.Extract(Path.Combine(ctx.ddlcFolder, "game"), assetsFolder, AssetsPage.RequiredRpas, () =>
                {
                    installProgress.Value++;
                    Application.DoEvents();
                });
                GameAssets.RestoreOutfits(assetsFolder, Path.Combine(ctx.installPath, "kept-outfits"));
                // The archives taken from a downloaded zip have done their job.
                if (ctx.ddlcFolder == Path.Combine(Path.GetTempPath(), "AfterDesk-ddlc"))
                    Directory.Delete(ctx.ddlcFolder, true);
                Application.DoEvents();
                return true;
            }
            catch (Exception ex)
            {
                MessageBox.Show("The game files could not be unpacked: " + ex.Message + "\r\n\r\nCheck that the disk has free space and that DDLC is complete, then run the installer again.", "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                Application.Exit();
                return false;
            }
        }

        /// <summary>Optional: a failure is reported and the install carries on.</summary>
        private void DownloadChessNetworks()
        {
            installStatusLabel.Text = "Downloading the Maia chess networks...";
            string folder = Path.Combine(ctx.installPath, "assets", "chess");
            Task<bool> download = Task.Run(() => MaiaNetworks.Download(folder));
            while (!download.IsCompleted)
            {
                Application.DoEvents();
                Thread.Sleep(50);
            }
            if (!download.Result)
            {
                MessageBox.Show("The Maia chess networks could not be downloaded. AfterDesk is installed and chess works without them.\r\n\r\nThe guide says how to add them by hand.", "Chess networks", MessageBoxButtons.OK, MessageBoxIcon.Information);
            }
        }

        private void DownloadOutfits()
        {
            installStatusLabel.Text = "Downloading the fan outfits...";
            Task<bool> download = Task.Run(() => Outfits.Download(Path.Combine(ctx.installPath, "assets", "images")));
            while (!download.IsCompleted)
            {
                Application.DoEvents();
                Thread.Sleep(50);
            }
            if (!download.Result)
            {
                MessageBox.Show("The fan outfits could not be downloaded. AfterDesk is installed and works without them.\r\n\r\nRun the installer again later to get them.", "Outfits", MessageBoxButtons.OK, MessageBoxIcon.Information);
            }
        }

        private void CreateShortcuts()
        {
            installStatusLabel.Text = "Creating shortcuts...";
            try
            {
                // Get paths
                string executablePath = Path.Combine(ctx.installPath, "AfterDesk.exe");
                string desktopPath = Environment.GetFolderPath(Environment.SpecialFolder.Desktop);
                // Start Menu\Programs\AfterDesk (the uninstaller removes this folder)
                string startMenuPath = Path.Combine(
                    Environment.GetFolderPath(Environment.SpecialFolder.Programs), "AfterDesk");

                // Create shortcuts using Shell.Link COM object
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;

                void CreateShortcut(string shortcutPath)
                {
                    dynamic shortcut = shell.CreateShortcut(shortcutPath);
                    shortcut.TargetPath = executablePath;
                    shortcut.WorkingDirectory = ctx.installPath;
                    shortcut.Description = "AfterDesk";
                    shortcut.IconLocation = executablePath;
                    shortcut.Save();
                    Marshal.FinalReleaseComObject(shortcut);
                }

                // Shortcuts from before the rename.
                File.Delete(Path.Combine(desktopPath, "DDLC Desktop.lnk"));
                File.Delete(Path.Combine(desktopPath, "AfterDesk.lnk"));
                string oldStartMenu = Path.Combine(Path.GetDirectoryName(startMenuPath)!, "DDLCDesktop");
                if (Directory.Exists(oldStartMenu))
                {
                    File.Delete(Path.Combine(oldStartMenu, "DDLC Desktop.lnk"));
                    File.Delete(Path.Combine(oldStartMenu, "AfterDesk.lnk"));
                    if (!Directory.EnumerateFileSystemEntries(oldStartMenu).Any())
                        Directory.Delete(oldStartMenu);
                }

                if (ctx.createDesktopShortcut)
                {
                    CreateShortcut(Path.Combine(desktopPath, "AfterDesk.lnk"));
                }
                if (ctx.createStartMenuShortcut)
                {
                    Directory.CreateDirectory(startMenuPath);
                    CreateShortcut(Path.Combine(startMenuPath, "AfterDesk.lnk"));
                }

                Marshal.FinalReleaseComObject(shell);
            }
            catch (Exception ex)
            {
                MessageBox.Show("An error occurred while creating shortcuts: " + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                Application.Exit();
            }
        }

    }
}
