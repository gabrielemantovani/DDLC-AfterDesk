namespace Installer
{
    internal static class Program
    {
        /// <summary>
        /// Arguments are only passed when the installer restarts itself as administrator:
        /// the choices made so far (see <see cref="InstallerContext.ToArgs"/>).
        /// </summary>
        [STAThread]
        static void Main(string[] args)
        {
            // Two at once would write over each other.
            using Mutex mutex = new(true, @"Local\AfterDesk.Setup", out bool first);
            if (!first && !Elevation.IsElevated)
            {
                MessageBox.Show("AfterDesk Setup is already open.", "AfterDesk Setup");
                return;
            }
            ApplicationConfiguration.Initialize();
            Application.Run(new MainForm(InstallerContext.FromArgs(args)));
        }
    }
}
