using Microsoft.Win32;
using System.Runtime.InteropServices;

namespace Installer
{
    /// <summary>What of the user's own an earlier install holds, and where to find one.</summary>
    internal static class EarlierInstall
    {
        /// <summary>Where the uninstaller puts outfits and chess games when user data is kept.</summary>
        public static string KeptByUninstaller => Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "AfterDesk-kept");

        private const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

        /// <summary>
        /// Install folders of earlier versions: the 4.x default, whatever old shortcuts and
        /// the start-with-Windows entry point at, and what an uninstall kept.
        /// </summary>
        public static List<string> Find(params string?[] shortcutFolders)
        {
            List<string> found =
            [
                KeptByUninstaller,
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), "DDLCDesktop"),
            ];
            using (RegistryKey? run = Registry.CurrentUser.OpenSubKey(RunKey))
            {
                foreach (string name in (string[])["DDLCDesktop", "AfterDesk"])
                {
                    if (run?.GetValue(name) is string command)
                        found.Add(Path.GetDirectoryName(command.Trim('"')) ?? "");
                }
            }
            try
            {
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
                foreach (string folder in shortcutFolders.OfType<string>().Where(Directory.Exists))
                {
                    foreach (string link in Directory.GetFiles(folder, "*.lnk").Where(l => Path.GetFileName(l).Contains("DDLC") || Path.GetFileName(l).Contains("AfterDesk")))
                        found.Add(Path.GetDirectoryName((string)shell.CreateShortcut(link).TargetPath) ?? "");
                }
                Marshal.FinalReleaseComObject(shell);
            }
            catch (Exception e) when (e is COMException or IOException or UnauthorizedAccessException or ArgumentException) { }
            return [.. found.Where(f => f.Length > 0 && Directory.Exists(f)).Distinct(StringComparer.OrdinalIgnoreCase)];
        }

        /// <summary>
        /// Copies added outfits, chess networks and saved games from <paramref name="old"/>
        /// into <paramref name="folder"/>. Nothing there is overwritten, and the old files stay.
        /// </summary>
        public static void CopyInto(string old, string folder)
        {
            if (string.Equals(Path.GetFullPath(old).TrimEnd('\\'), Path.GetFullPath(folder).TrimEnd('\\'), StringComparison.OrdinalIgnoreCase))
                return;
            foreach (string character in GameAssets.Characters)
            {
                string images = Path.Combine(old, "assets", "images", character);
                if (!Directory.Exists(images))
                    continue;
                foreach (string outfit in Directory.GetDirectories(images))
                    Copy(outfit, Path.Combine(folder, "assets", "images", character, Path.GetFileName(outfit)));
            }
            Copy(Path.Combine(old, "assets", "chess"), Path.Combine(folder, "assets", "chess"));
            Copy(Path.Combine(old, "Chess games"), Path.Combine(folder, "Chess games"));
        }

        private static void Copy(string from, string to)
        {
            if (!Directory.Exists(from))
                return;
            Directory.CreateDirectory(to);
            foreach (string file in Directory.GetFiles(from))
            {
                string target = Path.Combine(to, Path.GetFileName(file));
                if (!File.Exists(target))
                    File.Copy(file, target);
            }
            foreach (string inner in Directory.GetDirectories(from))
                Copy(inner, Path.Combine(to, Path.GetFileName(inner)));
        }

        /// <summary>
        /// Points a start-with-Windows entry, under either name, at the app in
        /// <paramref name="folder"/>. With none, none is added.
        /// </summary>
        public static void MoveAutostart(string folder, string runKey = RunKey)
        {
            using RegistryKey? run = Registry.CurrentUser.OpenSubKey(runKey, writable: true);
            if (run == null || (run.GetValue("DDLCDesktop") == null && run.GetValue("AfterDesk") == null))
                return;
            run.SetValue("AfterDesk", $"\"{Path.Combine(folder, "AfterDesk.exe")}\"");
            run.DeleteValue("DDLCDesktop", throwOnMissingValue: false);
        }
    }
}
