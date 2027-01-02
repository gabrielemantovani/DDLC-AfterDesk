using System.Diagnostics;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;

namespace Installer
{
    /// <summary>A problem the user can act on; its message says how.</summary>
    internal sealed class InstallException(string message) : Exception(message);

    /// <summary>
    /// The installing itself, with no window. The places it writes to are all given to it, so
    /// it can be tried on made-up folders.
    /// </summary>
    internal sealed class Installation
    {
        public const long SpaceNeeded = 500L * 1024 * 1024;

        public required string GameFolder { get; init; }
        public required string Folder { get; init; }
        /// <summary>Where the shortcuts go; null for none.</summary>
        public string? Desktop { get; init; }
        public string? StartMenu { get; init; }
        /// <summary>Lists the app under Windows' installed apps; null to leave that alone.</summary>
        public Action<string>? Register { get; init; }
        /// <summary>Whether a version from before the rename is running. Replaced in tests.</summary>
        public Func<bool>? OldAppRunning { get; init; }
        /// <summary>Folders whose outfits and chess games are brought along.</summary>
        public IReadOnlyList<string> EarlierInstalls { get; init; } = [];
        /// <summary>What the uninstaller kept, removed once it is all back.</summary>
        public string? Kept { get; init; }
        /// <summary>The app's files, as a zip.</summary>
        public required Func<Stream> Payload { get; init; }
        public Func<string, CancellationToken, Task<bool>> ChessNetworks { get; init; } = (folder, token) => MaiaNetworks.Download(folder, token: token);
        public Func<string, CancellationToken, Task<bool>> FanOutfits { get; init; } = (images, token) => Outfits.Download(images, token: token);

        /// <summary>The optional parts that could not be fetched, for the last screen.</summary>
        public List<string> Notes { get; } = [];

        public static readonly string[] Steps =
            ["Copying the app", "Unpacking your game files", "Getting the chess networks", "Getting the fan outfits", "Making shortcuts"];

        public static Stream EmbeddedPayload() =>
            Assembly.GetExecutingAssembly().GetManifestResourceStream(InstallerResources.payloadZipResourceName)
            ?? throw new InstallException("This installer is incomplete. Download it again.");

        /// <summary>
        /// Why <paramref name="folder"/> can't be installed into, or null if it can. The
        /// uninstaller deletes the whole folder, so one holding other things is refused.
        /// </summary>
        public static string? Problem(string folder, long? freeSpace = null, Func<bool>? oldAppRunning = null)
        {
            if (File.Exists(folder))
                return "A file is in the way. Choose another folder.";
            if (Directory.Exists(folder) && Directory.EnumerateFileSystemEntries(folder).Any() && !IsInstalled(folder))
                return "That folder already holds other files. Choose another one.";
            if (IsRunning(folder))
                return "AfterDesk is running. Quit it from its tray icon, then try again.";
            // What it saves after the first start of the new app would not come along, and
            // it may run from any folder.
            if ((oldAppRunning ?? OldAppIsRunning)())
                return "DDLC Desktop is running. Quit it from its tray icon, then try again.";
            long free = freeSpace ?? FreeSpace(folder);
            if (free < SpaceNeeded)
                return $"Not enough space on that drive: {free / 1024 / 1024} MB free, about {SpaceNeeded / 1024 / 1024} MB needed.";
            return null;
        }

        private static bool OldAppIsRunning() => Process.GetProcessesByName("DDLCDesktop").Length > 0;

        public static bool IsInstalled(string folder) =>
            new[] { "AfterDesk.exe", "DDLCDesktop.exe", "Uninstaller.exe", "kept-outfits" }
                .Any(name => File.Exists(Path.Combine(folder, name)) || Directory.Exists(Path.Combine(folder, name)));

        public const string AppsKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\AfterDesk";

        public static void AddToApps(string folder)
        {
            using var key = Microsoft.Win32.Registry.CurrentUser.CreateSubKey(AppsKey);
            key.SetValue("DisplayName", "AfterDesk");
            key.SetValue("DisplayIcon", Path.Combine(folder, "AfterDesk.exe"));
            key.SetValue("UninstallString", $"\"{Path.Combine(folder, "Uninstaller.exe")}\"");
            key.SetValue("InstallLocation", folder);
            key.SetValue("NoModify", 1);
            key.SetValue("NoRepair", 1);
            EarlierInstall.MoveAutostart(folder);
        }

        private static long FreeSpace(string folder)
        {
            try { return new DriveInfo(Path.GetPathRoot(Path.GetFullPath(folder))!).AvailableFreeSpace; }
            // A network share has no drive to ask; writing will tell.
            catch (Exception e) when (e is ArgumentException or IOException or UnauthorizedAccessException) { return long.MaxValue; }
        }

        private static bool IsRunning(string folder) => new[] { "AfterDesk.exe", "DDLCDesktop.exe" }.Any(name =>
        {
            string exe = Path.Combine(folder, name);
            if (!File.Exists(exe))
                return false;
            try
            {
                using FileStream _ = new(exe, FileMode.Open, FileAccess.ReadWrite, FileShare.Read);
                return false;
            }
            catch (IOException) { return true; }
            catch (UnauthorizedAccessException) { return false; }
        });

        /// <summary>
        /// Installs. <paramref name="step"/> gets the index into <see cref="Steps"/> as each
        /// starts. A first install that fails or is cancelled leaves nothing behind.
        /// </summary>
        public async Task Run(Action<int> step, CancellationToken token)
        {
            if (Problem(Folder, oldAppRunning: OldAppRunning) is string problem)
                throw new InstallException(problem);
            bool first = !Directory.Exists(Folder) || !Directory.EnumerateFileSystemEntries(Folder).Any();
            try
            {
                Directory.CreateDirectory(Folder);
                string assets = Path.Combine(Folder, "assets");
                string kept = Path.Combine(Folder, "kept-outfits");

                step(0);
                if (Directory.Exists(assets))
                {
                    // The game's files are replaced; outfits are put back after them, and the
                    // chess networks stay, in case they can't be downloaded again.
                    GameAssets.KeepOutfits(assets, kept);
                    foreach (string name in GameAssets.Folders)
                    {
                        if (Directory.Exists(Path.Combine(assets, name)))
                            Directory.Delete(Path.Combine(assets, name), true);
                    }
                }
                CopyApp(token);

                step(1);
                GameAssets.Extract(GameFolder, assets, GameAssets.RequiredRpas, token.ThrowIfCancellationRequested);
                GameAssets.RestoreOutfits(assets, kept);
                // Before the downloads, so that the user's own files are the ones that stay.
                CarryOver();

                step(2);
                if (!await ChessNetworks(Path.Combine(assets, "chess"), token))
                    Notes.Add("The chess networks could not be downloaded. Chess works without them; run the installer again to get them.");
                token.ThrowIfCancellationRequested();

                step(3);
                if (!await FanOutfits(Path.Combine(assets, "images"), token))
                    Notes.Add("The fan outfits could not be downloaded. Run the installer again to get them.");
                token.ThrowIfCancellationRequested();

                step(4);
                Register?.Invoke(Folder);
                try { Shortcuts(); }
                catch (Exception e) when (e is COMException or IOException or UnauthorizedAccessException)
                {
                    Notes.Add($"No shortcuts could be made ({e.Message}). Start AfterDesk from {Folder}.");
                }
                // The archives taken from a downloaded zip have done their job.
                if (GameFolder.StartsWith(DdlcFinder.ZipFolder, StringComparison.OrdinalIgnoreCase))
                    Directory.Delete(DdlcFinder.ZipFolder, true);
            }
            catch
            {
                if (first)
                {
                    try { Directory.Delete(Folder, true); }
                    catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
                }
                throw;
            }
        }

        private void CarryOver()
        {
            foreach (string old in EarlierInstalls)
            {
                try
                {
                    EarlierInstall.CopyInto(old, Folder);
                    if (string.Equals(old, Kept, StringComparison.OrdinalIgnoreCase))
                        Directory.Delete(old, true);
                }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException)
                {
                    Notes.Add($"Some outfits or chess games could not be copied ({e.Message}). They are still in {old}.");
                }
            }
        }

        private void CopyApp(CancellationToken token)
        {
            using ZipArchive zip = new(Payload());
            foreach (ZipArchiveEntry entry in zip.Entries.Where(e => e.Name.Length > 0))
            {
                token.ThrowIfCancellationRequested();
                entry.ExtractToFile(Path.Combine(Folder, entry.Name), overwrite: true);
            }
            // A copy from 4.x is still what its old shortcuts start.
            string old = Path.Combine(Folder, "DDLCDesktop.exe");
            if (File.Exists(old))
                File.Copy(Path.Combine(Folder, "AfterDesk.exe"), old, overwrite: true);
        }

        private void Shortcuts()
        {
            if (Desktop != null)
            {
                // Shortcuts from before the rename.
                File.Delete(Path.Combine(Desktop, "DDLC Desktop.lnk"));
                File.Delete(Path.Combine(Desktop, "DDLC AfterDesk.lnk"));
                Shortcut(Path.Combine(Desktop, "AfterDesk.lnk"));
            }
            if (StartMenu != null)
            {
                string old = Path.Combine(Path.GetDirectoryName(StartMenu)!, "DDLCDesktop");
                if (Directory.Exists(old))
                {
                    File.Delete(Path.Combine(old, "DDLC Desktop.lnk"));
                    File.Delete(Path.Combine(old, "DDLC AfterDesk.lnk"));
                    if (!Directory.EnumerateFileSystemEntries(old).Any())
                        Directory.Delete(old);
                }
                Directory.CreateDirectory(StartMenu);
                Shortcut(Path.Combine(StartMenu, "AfterDesk.lnk"));
            }
        }

        private void Shortcut(string path)
        {
            string exe = Path.Combine(Folder, "AfterDesk.exe");
            dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
            dynamic link = shell.CreateShortcut(path);
            link.TargetPath = exe;
            link.WorkingDirectory = Folder;
            link.Description = "AfterDesk";
            link.IconLocation = exe;
            link.Save();
            Marshal.FinalReleaseComObject(link);
            Marshal.FinalReleaseComObject(shell);
        }
    }
}
