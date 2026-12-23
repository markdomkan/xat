using Microsoft.UI.Xaml;

namespace Xat;

public partial class App : Application
{
    private Window? window;

    public App()
    {
        InitializeComponent();
        UnhandledException += (_, e) => CrashLog.Write(e.Exception);
        System.AppDomain.CurrentDomain.UnhandledException += (_, e) => CrashLog.Write(e.ExceptionObject as System.Exception);
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        Xat.ViewModels.Texts.UseSystemLanguage();
        window = new MainWindow();
        window.Activate();
    }
}

static class CrashLog
{
    public static void Write(System.Exception? ex)
    {
        try
        {
            var dir = System.IO.Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData), "Xat");
            System.IO.Directory.CreateDirectory(dir);
            System.IO.File.AppendAllText(System.IO.Path.Combine(dir, "crash.log"), $"[{System.DateTime.Now:O}] {ex}\n\n");
        }
        catch { }
    }
}
