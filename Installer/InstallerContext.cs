namespace Installer
{
    /// <summary>The choices made in the window, which a restart as administrator carries over.</summary>
    public class InstallerContext
    {
        public string ddlcFolder = string.Empty;
        /// <summary>The folder AfterDesk gets its own folder in; empty for the default.</summary>
        public string installFolder = string.Empty;
        public bool createStartMenuShortcut = true;
        public bool createDesktopShortcut = true;

        public List<string> ToArgs(string folder)
        {
            List<string> args = ["--install-folder", folder];
            if (ddlcFolder.Length > 0)
                args.AddRange(["--ddlc", ddlcFolder]);
            if (!createStartMenuShortcut)
                args.Add("--no-start-menu");
            if (!createDesktopShortcut)
                args.Add("--no-desktop");
            return args;
        }

        /// <summary>Reads what <see cref="ToArgs"/> wrote.</summary>
        public static InstallerContext FromArgs(string[] args)
        {
            InstallerContext ctx = new();
            for (int i = 0; i < args.Length; i++)
            {
                string? value = i + 1 < args.Length ? args[i + 1] : null;
                switch (args[i])
                {
                    case "--ddlc" when value != null:
                        ctx.ddlcFolder = value;
                        i++;
                        break;
                    case "--install-folder" when value != null:
                        ctx.installFolder = value;
                        i++;
                        break;
                    case "--no-start-menu":
                        ctx.createStartMenuShortcut = false;
                        break;
                    case "--no-desktop":
                        ctx.createDesktopShortcut = false;
                        break;
                }
            }
            return ctx;
        }
    }
}
