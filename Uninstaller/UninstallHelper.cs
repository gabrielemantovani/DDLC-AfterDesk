using Microsoft.Win32;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Security;

namespace Uninstaller
{
    internal static class UninstallHelper
    {
        private const string RUN_KEY = @"Software\Microsoft\Windows\CurrentVersion\Run";
        private const string APP_NAME = "AfterDesk";

        /// <summary>Where the app keeps settings, chat history and logs (%APPDATA%\AfterDesk).</summary>
        public static string UserDataDir =>
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), APP_NAME);

        /// <summary>The same folder under the app's old name, which is copied, not moved.</summary>
        private static string OldUserDataDir =>
            Path.Combine(Path.GetDirectoryName(UserDataDir)!, "DDLCDesktop");

        /// <summary>Where outfits and chess games wait for the next install (Installer/EarlierInstall.cs).</summary>
        private static string KeptDir => Path.Combine(Path.GetDirectoryName(UserDataDir)!, "AfterDesk-kept");

        /// <summary>Copies the outfits and saved chess games of an install into <paramref name="kept"/>.</summary>
        public static void KeepFiles(string installPath, string kept)
        {
            foreach (string part in (string[])[Path.Combine("assets", "images"), "Chess games"])
            {
                string from = Path.Combine(installPath, part);
                if (!Directory.Exists(from))
                {
                    continue;
                }
                foreach (string file in Directory.EnumerateFiles(from, "*", SearchOption.AllDirectories))
                {
                    string relative = Path.GetRelativePath(installPath, file);
                    // assets\images\<character>\<outfit>\file: only what lies in an outfit's folder.
                    if (part != "Chess games" && relative.Split(Path.DirectorySeparatorChar).Length < 5)
                    {
                        continue;
                    }
                    string target = Path.Combine(kept, relative);
                    Directory.CreateDirectory(Path.GetDirectoryName(target)!);
                    File.Copy(file, target, overwrite: true);
                }
            }
        }

        /// <summary>Whether there is anything of the user's to offer deleting.</summary>
        public static bool HasUserData => Directory.Exists(UserDataDir) || Directory.Exists(OldUserDataDir) || HasSavedApiKey();

        public static void Uninstall(string installPath, bool deleteUserData)
        {
            // First, so that nothing is removed if it fails.
            if (!deleteUserData)
            {
                KeepFiles(installPath, KeptDir);
            }
            else if (Directory.Exists(KeptDir))
            {
                Directory.Delete(KeptDir, recursive: true);
            }
            CleanRegistry();
            CleanShortcuts();
            DeleteFiles(installPath);
            if (deleteUserData)
            {
                if (Directory.Exists(UserDataDir))
                {
                    Directory.Delete(UserDataDir, recursive: true);
                }
                if (Directory.Exists(OldUserDataDir))
                {
                    Directory.Delete(OldUserDataDir, recursive: true);
                }
                DeleteApiKey();
            }
        }

        /// <summary>
        /// Whether files can be created and deleted in <paramref name="folder"/> with this
        /// process's rights (a protected folder like Program Files needs administrator).
        /// </summary>
        public static bool CanModify(string folder)
        {
            string probe = Path.Combine(folder, ".afterdesk-uninstall-test-" + Guid.NewGuid().ToString("N"));
            try
            {
                File.WriteAllText(probe, "");
                File.Delete(probe);
                return true;
            }
            catch (Exception e) when (e is UnauthorizedAccessException or IOException or SecurityException)
            {
                return false;
            }
        }

        /// <summary>
        /// The app keeps the API key in Windows Credential Manager under this name
        /// (AfterDesk's secrets.rs: user "api_key", service "AfterDesk").
        /// </summary>
        private const string API_KEY_CREDENTIAL = "api_key.AfterDesk";
        /// <summary>The Gemini key backup, if one was set.</summary>
        private const string VISION_KEY_CREDENTIAL = "vision_key.AfterDesk";
        private const string GROQ_KEY_CREDENTIAL = "groq_key.AfterDesk";
        private const int CRED_TYPE_GENERIC = 1;

        [DllImport("advapi32.dll", EntryPoint = "CredDeleteW", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool CredDelete(string target, int type, int flags);

        [DllImport("advapi32.dll", EntryPoint = "CredReadW", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool CredRead(string target, int type, int flags, out IntPtr credential);

        [DllImport("advapi32.dll")]
        private static extern void CredFree(IntPtr buffer);

        private static bool HasSavedApiKey()
        {
            if (!CredRead(API_KEY_CREDENTIAL, CRED_TYPE_GENERIC, 0, out IntPtr credential)
                && !CredRead(VISION_KEY_CREDENTIAL, CRED_TYPE_GENERIC, 0, out credential)
                && !CredRead(GROQ_KEY_CREDENTIAL, CRED_TYPE_GENERIC, 0, out credential))
            {
                return false;
            }
            CredFree(credential);
            return true;
        }

        private static void DeleteApiKey()
        {
            // Fails harmlessly if there is no saved key.
            CredDelete(API_KEY_CREDENTIAL, CRED_TYPE_GENERIC, 0);
            CredDelete(VISION_KEY_CREDENTIAL, CRED_TYPE_GENERIC, 0);
            CredDelete(GROQ_KEY_CREDENTIAL, CRED_TYPE_GENERIC, 0);
            foreach (string name in new[] { "api_key", "vision_key", "groq_key" })
            {
                CredDelete(name + ".DDLCDesktop", CRED_TYPE_GENERIC, 0);
            }
        }

        private static void CleanRegistry()
        {
            using RegistryKey? key = Registry.CurrentUser.OpenSubKey(RUN_KEY, writable: true);
            key?.DeleteValue(APP_NAME, throwOnMissingValue: false);
            key?.DeleteValue("DDLCDesktop", throwOnMissingValue: false);
            // The entry in Windows' list of installed apps (the installer's Installation.AppsKey).
            Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\AfterDesk", throwOnMissingSubKey: false);
        }

        private static void CleanShortcuts()
        {
            // The second name is from before the rename.
            foreach (string name in (string[])["AfterDesk.lnk", "DDLC AfterDesk.lnk", "DDLC Desktop.lnk"])
            {
                string desktopEntry = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Desktop), name);
                if (File.Exists(desktopEntry))
                    File.Delete(desktopEntry);
            }

            // The installer's Start Menu folder (Start Menu\Programs\AfterDesk), the old one,, and the one
            // older uninstallers looked for.
            string[] startMenuFolders =
            [
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), APP_NAME),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "DDLCDesktop"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.StartMenu), "DDLC Desktop"),
            ];
            foreach (string folder in startMenuFolders)
            {
                if (Directory.Exists(folder))
                    Directory.Delete(folder, true);
            }
        }

        private static void DeleteFiles(string installPath)
        {
            if (Directory.Exists(installPath))
                Directory.Delete(installPath, recursive: true);
        }

        /// <summary>
        /// Deletes this temporary copy of the uninstaller once it has exited (a running
        /// executable can't delete itself).
        /// </summary>
        public static void DeleteSelfAfterExit()
        {
            string self = Environment.ProcessPath!;
            if (!self.StartsWith(Path.GetTempPath(), StringComparison.OrdinalIgnoreCase))
                return;
            try
            {
                Process.Start(new ProcessStartInfo
                {
                    FileName = Path.Combine(Environment.SystemDirectory, "cmd.exe"),
                    // ping waits about two seconds, giving this process time to exit.
                    Arguments = $"/c ping 127.0.0.1 -n 3 > nul & del /f /q \"{self}\"",
                    CreateNoWindow = true,
                    UseShellExecute = false,
                    WorkingDirectory = Path.GetTempPath(),
                });
            }
            catch (Exception)
            {
                // Only a leftover file in %TEMP%.
            }
        }
    }
}
