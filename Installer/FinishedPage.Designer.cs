namespace Installer
{
    partial class FinishedPage
    {
        /// <summary> 
        /// Required designer variable.
        /// </summary>
        private System.ComponentModel.IContainer components = null;

        /// <summary> 
        /// Clean up any resources being used.
        /// </summary>
        /// <param name="disposing">true if managed resources should be disposed; otherwise, false.</param>
        protected override void Dispose(bool disposing)
        {
            if (disposing && (components != null))
            {
                components.Dispose();
            }
            base.Dispose(disposing);
        }

        #region Component Designer generated code

        /// <summary> 
        /// Required method for Designer support - do not modify 
        /// the contents of this method with the code editor.
        /// </summary>
        private void InitializeComponent()
        {
            label1 = new Label();
            panel1 = new Panel();
            startDDLCDesktop = new CheckBox();
            panel1.SuspendLayout();
            SuspendLayout();
            // 
            // label1
            // 
            label1.Location = new Point(13, 16);
            label1.Name = "label1";
            label1.Size = new Size(341, 19);
            label1.TabIndex = 0;
            label1.Text = "If you have any problems, open an issue on the GitHub page.\r\n\r\n";
            // 
            // panel1
            // 
            panel1.Controls.Add(startDDLCDesktop);
            panel1.Controls.Add(label1);
            panel1.Dock = DockStyle.Fill;
            panel1.Location = new Point(0, 0);
            panel1.Name = "panel1";
            panel1.Size = new Size(432, 243);
            panel1.TabIndex = 1;
            // 
            // startDDLCDesktop
            // 
            startDDLCDesktop.AutoSize = true;
            startDDLCDesktop.Checked = true;
            startDDLCDesktop.CheckState = CheckState.Checked;
            startDDLCDesktop.Location = new Point(13, 128);
            startDDLCDesktop.Name = "startDDLCDesktop";
            startDDLCDesktop.Size = new Size(126, 19);
            startDDLCDesktop.TabIndex = 5;
            startDDLCDesktop.Text = "Start DDLC AfterDesk";
            startDDLCDesktop.UseVisualStyleBackColor = true;
            // 
            // FinishedPage
            // 
            AutoScaleDimensions = new SizeF(7F, 15F);
            AutoScaleMode = AutoScaleMode.Font;
            Controls.Add(panel1);
            Name = "FinishedPage";
            Size = new Size(432, 243);
            panel1.ResumeLayout(false);
            panel1.PerformLayout();
            ResumeLayout(false);
        }

        #endregion

        private Label label1;
        private Panel panel1;
        private CheckBox startDDLCDesktop;
    }
}
