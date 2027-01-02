using System.Drawing.Drawing2D;
using System.Reflection;

namespace Installer
{
    /// <summary>
    /// One window: a screen to check and press Install on, the progress, and the end. Sizes
    /// are in pixels at 100% scaling.
    /// </summary>
    internal sealed class MainForm : Form
    {
        /// <summary>The app's DISCORD_INVITE in services/mod.rs.</summary>
        private const string Discord = "https://discord.gg/9fGzjwsUR7";

        private static readonly Color Ink = ColorTranslator.FromHtml("#1A1A1A");
        private static readonly Color Pink = ColorTranslator.FromHtml("#FFBCE1");
        private static readonly Color Pale = ColorTranslator.FromHtml("#FEE6F4");
        private static readonly Color Blue = ColorTranslator.FromHtml("#6ECFF6");
        /// <summary>Text that says something is wrong.</summary>
        private static readonly Color Warning = ColorTranslator.FromHtml("#A3262A");

        private readonly InstallerContext ctx;
        private readonly float zoom;
        private readonly Panel body = new() { Dock = DockStyle.Fill };
        private readonly Button primary;
        private readonly Button secondary;
        private readonly Label title;
        private readonly System.Windows.Forms.Timer lookForGame = new() { Interval = 3000 };
        private CancellationTokenSource? installing;
        private bool finished;

        // The first screen.
        private Label gameState = null!;
        private Label folderState = null!;
        private Label message = null!;
        private CheckBox desktop = null!;
        private CheckBox startMenu = null!;
        private CheckBox launch = null!;
        private string parent;

        public MainForm(InstallerContext ctx, float zoom = 1)
        {
            this.ctx = ctx;
            this.zoom = zoom;
            parent = ctx.installFolder.Length > 0 ? ctx.installFolder : DefaultParent();

            Text = "AfterDesk Setup";
            Font = new Font("Segoe UI", 9.75f * zoom);
            AutoScaleMode = AutoScaleMode.None;
            BackColor = Pale;
            ForeColor = Ink;
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            ClientSize = new Size(S(600), S(456));
            try { Icon = Icon.ExtractAssociatedIcon(Environment.ProcessPath!); }
            catch (Exception e) when (e is ArgumentException or IOException) { }

            Panel header = new() { Dock = DockStyle.Top, Height = S(84), BackColor = Pink };
            PictureBox logo = new() { Bounds = Box(20, 8, 68, 68), SizeMode = PictureBoxSizeMode.Zoom };
            using (Stream? stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("Installer.Resources.logo.png"))
            {
                if (stream != null)
                    logo.Image = new Bitmap(stream);
            }
            title = new() { Bounds = Box(108, 14, 470, 36), Font = new Font("Segoe UI Semibold", 17f * zoom) };
            Label tagline = new() { Bounds = Box(110, 52, 470, 22), Text = "An unofficial fan project, not affiliated with Team Salvato." };
            header.Controls.AddRange([logo, title, tagline]);

            Panel footer = new() { Dock = DockStyle.Bottom, Height = S(60), BackColor = Pink };
            LinkLabel discord = Link("Help on Discord", 20, 19, () => Open(Discord));
            discord.LinkColor = discord.ActiveLinkColor = Ink;
            primary = NewButton(452, 12, 128, true);
            secondary = NewButton(316, 12, 124, false);
            footer.Controls.AddRange([discord, primary, secondary]);
            primary.Click += (_, _) => Primary();
            secondary.Click += (_, _) => Secondary();

            Controls.AddRange([body, header, footer]);
            AcceptButton = primary;
            lookForGame.Tick += (_, _) => FindGame();
            FormClosing += Closing_;
            ShowSetup();
        }

        private static string DefaultParent()
        {
            // An earlier install in Documents is updated where it is.
            string documents = Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments);
            return Installation.IsInstalled(Path.Combine(documents, "AfterDesk"))
                ? documents
                : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs");
        }

        private string Target => Path.Combine(parent, "AfterDesk");

        private void ShowSetup()
        {
            Clear("Set up AfterDesk");
            Heading("Your copy of Doki Doki Literature Club", 14);
            gameState = Text_("", 24, 38, 420, 40);
            Button browse = NewButton(456, 40, 124, false);
            browse.Text = "Browse...";
            browse.Click += (_, _) => BrowseGame();
            LinkLabel download = Link("Don't have it? It is free at ddlc.moe", 24, 80, () => Open(DdlcFinder.DownloadPage));

            Heading("Install to", 112);
            folderState = Text_("", 24, 136, 420, 40);
            Button change = NewButton(456, 138, 124, false);
            change.Text = "Change...";
            change.Click += (_, _) => BrowseFolder();

            desktop = Check("Desktop shortcut", 24, 184, ctx.createDesktopShortcut);
            startMenu = Check("Start menu shortcut", 24, 208, ctx.createStartMenuShortcut);
            message = Text_("", 24, 242, 552, 62);
            message.ForeColor = Warning;
            body.Controls.AddRange([browse, download, change]);

            primary.Text = "Install";
            primary.Visible = true;
            primary.Enabled = false;
            secondary.Text = "Cancel";
            secondary.Enabled = true;
            secondary.Visible = true;
            FindGame();
            ShowFolder();
        }

        private bool looking;

        private async void FindGame()
        {
            if (!DdlcFinder.IsGame(ctx.ddlcFolder))
            {
                if (looking)
                    return;
                looking = true;
                // Off the window's thread: taking the archives out of a zip takes a while.
                string? download = await Task.Run(DdlcFinder.Find);
                looking = false;
                if (IsDisposed || finished || installing != null)
                    return;
                if (!DdlcFinder.IsGame(ctx.ddlcFolder))
                    ctx.ddlcFolder = download ?? "";
            }
            bool found = ctx.ddlcFolder.Length > 0;
            if (found)
                lookForGame.Stop();
            else
                lookForGame.Start();
            gameState.Text = found
                ? "Found: " + Short(ctx.ddlcFolder)
                : "Not found yet. Download the zip to your Downloads folder and it is picked up on its own.";
            UpdateInstall();
        }

        /// <summary>A long path keeps its start and end.</summary>
        private static string Short(string path) =>
            path.Length <= 100 ? path : path[..40] + "..." + path[^55..];

        private void ShowFolder()
        {
            folderState.Text = Short(Target);
            UpdateInstall();
        }

        private void UpdateInstall()
        {
            string? problem = Installation.Problem(Target);
            bool oneDrive = Target.Contains("OneDrive", StringComparison.OrdinalIgnoreCase);
            message.Text = problem
                ?? (Installation.IsInstalled(Target) ? "AfterDesk is already here. It will be updated; your chats and outfits stay."
                : oneDrive ? "This folder is in OneDrive, which can lock files. Another folder is safer." : "");
            primary.Enabled = ctx.ddlcFolder.Length > 0 && problem == null;
        }

        private void BrowseGame()
        {
            using OpenFileDialog dialog = new()
            {
                Title = "Choose the DDLC zip, or DDLC.exe in the game folder",
                Filter = "DDLC zip or program|*.zip;DDLC.exe;*.rpa",
            };
            if (dialog.ShowDialog(this) != DialogResult.OK)
                return;
            string picked = dialog.FileName;
            string? folder = picked.EndsWith(".zip", StringComparison.OrdinalIgnoreCase)
                ? DdlcFinder.FromZip(picked)
                : Path.GetDirectoryName(picked.EndsWith(".rpa", StringComparison.OrdinalIgnoreCase) ? Path.GetDirectoryName(picked)! : picked);
            if (folder != null && DdlcFinder.IsGame(folder))
            {
                ctx.ddlcFolder = folder;
                FindGame();
            }
            else
            {
                message.Text = "That is not a complete copy of DDLC. Choose the zip from ddlc.moe, or DDLC.exe in the unpacked game.";
            }
        }

        private void BrowseFolder()
        {
            using FolderBrowserDialog dialog = new() { Description = "AfterDesk gets its own folder inside the one you choose.", UseDescriptionForTitle = true };
            if (dialog.ShowDialog(this) != DialogResult.OK)
                return;
            // Choosing an AfterDesk folder itself means that one.
            string chosen = dialog.SelectedPath;
            parent = Path.GetFileName(chosen).Equals("AfterDesk", StringComparison.OrdinalIgnoreCase)
                ? Path.GetDirectoryName(chosen) ?? chosen
                : chosen;
            ShowFolder();
        }

        private void Primary()
        {
            if (finished)
            {
                if (launch.Checked)
                {
                    try { Elevation.StartUnelevated(Path.Combine(Target, "AfterDesk.exe"), Target); }
                    catch (Exception e) { MessageBox.Show(this, "AfterDesk could not be started: " + e.Message, Text); }
                }
                Close();
            }
            else if (installing == null)
            {
                Install();
            }
        }

        private void Secondary()
        {
            if (installing != null)
            {
                installing.Cancel();
                secondary.Enabled = false;
                secondary.Text = "Stopping...";
            }
            else
            {
                Close();
            }
        }

        private void Closing_(object? sender, FormClosingEventArgs e)
        {
            // Closing while it works cancels first, so nothing is left half done.
            if (installing != null)
            {
                e.Cancel = true;
                Secondary();
            }
        }

        private async void Install()
        {
            ctx.createDesktopShortcut = desktop.Checked;
            ctx.createStartMenuShortcut = startMenu.Checked;
            if (!FolderAccess.CanWrite(FirstExisting(Target)))
            {
                Elevation.OfferRestart($"Installing here needs administrator permission:\r\n{Target}", ctx.ToArgs(parent));
                return;
            }
            lookForGame.Stop();
            Installation installation = new()
            {
                GameFolder = Path.Combine(ctx.ddlcFolder, "game"),
                Folder = Target,
                Desktop = ctx.createDesktopShortcut ? Environment.GetFolderPath(Environment.SpecialFolder.Desktop) : null,
                StartMenu = ctx.createStartMenuShortcut ? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "AfterDesk") : null,
                Payload = Installation.EmbeddedPayload,
                Register = Installation.AddToApps,
                // Looked for now: the old shortcuts are replaced at the end.
                EarlierInstalls = EarlierInstall.Find(
                    Environment.GetFolderPath(Environment.SpecialFolder.Desktop),
                    Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "DDLCDesktop"),
                    Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "AfterDesk")),
                Kept = EarlierInstall.KeptByUninstaller,
            };

            Label[] steps = ShowProgress();
            using CancellationTokenSource source = new();
            installing = source;
            Progress<int> progress = new(at => Mark(steps, at));
            try
            {
                await Task.Run(() => installation.Run(at => ((IProgress<int>)progress).Report(at), source.Token));
                installing = null;
                ShowDone(installation.Notes);
            }
            catch (OperationCanceledException) when (source.IsCancellationRequested)
            {
                installing = null;
                ShowSetup();
                message.Text = "Cancelled.";
            }
            catch (Exception e)
            {
                installing = null;
                ShowSetup();
                message.Text = Explain(e);
                if (e is UnauthorizedAccessException)
                    Elevation.OfferRestart(Explain(e), ctx.ToArgs(parent));
            }
        }

        private static string Explain(Exception e) => e switch
        {
            InstallException => e.Message,
            UnauthorizedAccessException => "Windows refused access to a file. Quit AfterDesk and any antivirus scan of the folder, then try again.",
            InvalidDataException => "Your copy of DDLC seems damaged. Download it again from ddlc.moe.",
            IOException => "A file could not be written: " + e.Message + " Check free space, quit AfterDesk and try again.",
            _ => "Installing failed: " + e.Message,
        };

        private static string FirstExisting(string folder)
        {
            while (!Directory.Exists(folder) && Path.GetDirectoryName(folder) is string up)
                folder = up;
            return folder;
        }

        private Label[] ShowProgress()
        {
            Clear("Installing");
            Label[] steps = Installation.Steps.Select((name, i) => Text_("\u25CB  " + name, 24, 30 + i * 36, 552, 26)).ToArray();
            ProgressBar bar = new() { Bounds = Box(24, 230, 552, 14), Style = ProgressBarStyle.Marquee };
            body.Controls.Add(bar);
            Text_("Downloads can take a few minutes.", 24, 258, 552, 24);
            primary.Visible = false;
            secondary.Text = "Cancel";
            secondary.Enabled = true;
            return steps;
        }

        private void Mark(Label[] steps, int at)
        {
            if (installing == null)
                return;
            for (int i = 0; i < steps.Length; i++)
            {
                steps[i].Text = (i < at ? "\u2713  " : i == at ? "\u25CF  " : "\u25CB  ") + Installation.Steps[i];
                steps[i].Font = i == at ? new Font(Font, FontStyle.Bold) : Font;
            }
        }

        private void ShowDone(List<string> notes)
        {
            finished = true;
            Clear("AfterDesk is ready");
            Text_("On first start, AfterDesk helps you get a free model key. You can skip it.", 24, 24, 552, 44);
            body.Controls.Add(Link("Get a free OpenRouter key now", 24, 72, () => Open("https://openrouter.ai/keys")));
            launch = Check("Start AfterDesk", 24, 112, true);
            Label problems = Text_(string.Join("\r\n\r\n", notes), 24, 148, 552, 160);
            problems.ForeColor = Warning;
            primary.Text = "Finish";
            primary.Visible = true;
            primary.Enabled = true;
            secondary.Visible = false;
        }

        private void Open(string url)
        {
            try { Elevation.OpenUrlUnelevated(url); }
            catch (Exception) { MessageBox.Show(this, "Open " + url + " in your browser.", Text); }
        }

        private int S(int pixels) => (int)Math.Round(pixels * DeviceDpi / 96f * zoom);

        private Rectangle Box(int x, int y, int width, int height) => new(S(x), S(y), S(width), S(height));

        private void Clear(string heading)
        {
            title.Text = heading;
            foreach (Control control in body.Controls.Cast<Control>().ToArray())
                control.Dispose();
            body.Controls.Clear();
        }

        private Label Text_(string text, int x, int y, int width, int height)
        {
            // Paths hold '&', which is not a shortcut key here.
            Label label = new() { Text = text, Bounds = Box(x, y, width, height), UseMnemonic = false };
            body.Controls.Add(label);
            return label;
        }

        private void Heading(string text, int y) => Text_(text, 24, y, 552, 24).Font = new Font("Segoe UI Semibold", 10.5f * zoom);

        private CheckBox Check(string text, int x, int y, bool on)
        {
            CheckBox box = new() { Text = text, Location = new Point(S(x), S(y)), AutoSize = true, Checked = on };
            body.Controls.Add(box);
            return box;
        }

        private LinkLabel Link(string text, int x, int y, Action go)
        {
            LinkLabel link = new() { Text = text, Location = new Point(S(x), S(y)), AutoSize = true, LinkColor = Ink, ActiveLinkColor = Ink };
            link.LinkClicked += (_, _) => go();
            return link;
        }

        private Button NewButton(int x, int y, int width, bool main)
        {
            Button button = new()
            {
                Bounds = Box(x, y, width, 36),
                FlatStyle = FlatStyle.Flat,
                BackColor = main ? Blue : Pale,
                ForeColor = Ink,
                Font = new Font("Segoe UI Semibold", 9.75f * zoom),
                Cursor = Cursors.Hand,
            };
            button.FlatAppearance.BorderColor = main ? Blue : Ink;
            if (main)
                button.EnabledChanged += (_, _) => button.BackColor = button.Enabled ? Blue : Color.Gainsboro;
            return button;
        }
    }
}
