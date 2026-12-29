THESPADE ADVENTURES
An adventure among the vines of a giant forest


BEFORE YOU START

There is nothing to install. You need a keyboard and a mouse, or a touchpad.

[windows] If this folder is still inside a ZIP archive, right-click the archive, choose "Extract All",
[windows] and open the folder that appears. The game does not start from inside the archive.
[macos linux] If this folder is still inside an archive, extract it.
The programs need the other files you find here: if you move the folder, move all of it.


HOW TO PLAY

There are two ways. The game is the same.

1. In a window of its own. This is the fastest way on this computer.

[windows]    Double-click "thespade" (some computers show it as "thespade.exe").
[macos]    Double-click "TheSpade Adventures".
[linux]    Double-click "thespade", or open a terminal in this folder and type:
[linux]       ./thespade

2. In the browser, on this computer and on every other one in the same home network.

[windows macos]    Double-click "thespade-server": the window of the server opens, then the browser.
[linux]    Double-click "Gioca nel browser" (play in the browser): the window of the server opens,
[linux]    then the browser. Or open a terminal in this folder and type:
[linux]       ./thespade-server

   Keep the window of the server open while you play: when you close it, the server stops. If it is
   already running, another double click only opens the game in the browser.
   Chrome, Edge, Brave, Firefox and Safari 16.4 all work, and so do newer versions.

The game speaks English, Italian and Spanish. It starts in the language of your system: to change
it, open Options, then Language.
The menu of the game and "GUIDE.txt" explain the controls, the heroes and the superpowers.
[macos] Where the game says Alt, press the Option key (⌥).


THE FIRST TIME

[windows] - If you see "Windows protected your PC", choose "More info" and then "Run anyway".
[windows]   Windows says this about every program without a paid signature.
[windows] - If "Smart App Control" blocks it instead, the program cannot start here. Run the server on
[windows]   another computer and play here in the browser.
[windows] - If Windows asks whether thespade-server may use the network, allow it for private networks:
[windows]   it is only needed to play from the other computers at home.
[windows] - The first start can take a minute, because the antivirus checks the program.
[macos] - The game needs a Mac with an Apple processor (M1 or newer) and macOS 14.2 or newer.
[macos] - macOS blocks programs that do not come from a registered developer. Close the message, open
[macos]   System Settings, then Privacy & Security, and at the bottom of the page choose "Open Anyway".
[macos]   This goes for the game and for the server.
[macos] - If macOS says that the program is damaged, it usually only lacks a signature. If you trust
[macos]   whoever gave you the game, open the app Terminal and type this, with a space at the end:
[macos]      xattr -dr com.apple.quarantine
[macos]   Drag this folder into the window of the Terminal, press Enter and try again.
[macos] - If macOS asks whether thespade-server may accept incoming connections, allow it: it is only
[macos]   needed to play from the other computers at home.
[linux] - If the system asks whether "Gioca nel browser" can be trusted, say yes.
[linux] - If a double click does nothing or opens a text, use the terminal. If the terminal answers
[linux]   "Permission denied", the permission to run was lost while copying. To give it back:
[linux]      chmod +x thespade thespade-server
[linux] - If the terminal answers "GLIBC ... not found", this Linux is too old: you need one from 2022
[linux]   or later. Update the system, or run the server on another computer at home and play here
[linux]   in the browser.


FROM ANOTHER COMPUTER AT HOME

1. Start the server on this computer, as described above. Its window says:
      On other devices:  http://192.168.1.20:8080
2. On the other computer, open the browser and type that whole address, with http:// in front.

If the other computer does not find the game:

- Both computers have to be on the same network. A guest network is a separate one.
- This computer has to stay on, and must not go to sleep.
[windows] - Windows keeps a network closed if it takes it for a public one. Open Settings, then Network &
[windows]   internet, then the properties of your home network, and choose "Private network".
[windows] - The firewall has to let thespade-server through: open Windows Security, then Firewall & network
[windows]   protection, then "Allow an app through firewall".
[macos] - The firewall has to let thespade-server through: open System Settings, then Network, then
[macos]   Firewall, then Options.
[linux] - The firewall may block port 8080. To open it:
[linux]      sudo firewall-cmd --add-port=8080/tcp     (Fedora, until the next restart)
[linux]      sudo ufw allow 8080/tcp                   (Ubuntu)
- On a Mac the browser may ask for permission to use the local network. Allow it.

For phones and tablets with Android there is an app that you play with your fingers: copy the file
TheSpade-android.apk to the device and open it. It needs neither the server nor the network.


IF SOMETHING GOES WRONG

- Nothing happens: wait a minute and try again. If the game is already open, its window may be
  behind the others.
- The window is larger than the screen: press F. The game fills the whole screen and you see all of
  it. Press F again to go back to the window.
- The browser does not open: open it yourself and copy the address from the window of the server.
- The server does not find the game: the folder "web" has to be next to "thespade-server". Copy the
  whole folder again.
- The game closes at once or stays black: update the driver of the graphics card and restart the
  computer. If that is not enough, try the other way to play, or another computer.
- The game stutters: plug the laptop in, close other programs and, in the Options of the game, set
  Priority to Smoothness and lower the Graphics Quality.
[linux] - The touchpad stops when you press a key: the system switches it off while you type. In KDE open
[linux]   System Settings, Touchpad, and clear "Disable while typing". Elsewhere the option has a
[linux]   similar name.
[windows] - The touchpad stops when you press a key: the system switches it off while you type. Open
[windows]   Settings, Bluetooth & devices, Touchpad, and choose the highest sensitivity.
- The game is extremely slow: the computer draws without its graphics card. Update its driver and,
  if you play in the browser, switch on graphics acceleration in the settings of the browser.
[windows] - A program has disappeared from the folder: the antivirus does not know it and has put it aside.
[windows]   Open Windows Security, Virus & threat protection, Protection history, and restore it.
[windows] - Windows asks whether to turn on Sticky Keys: this happens when you press Shift five times in a
[windows]   row. Answer No, and in the game use the E key instead of Shift.
- Port 8080 is taken: the server uses the next free one and says which. To choose it yourself,
  change "config/thespade.toml", which the server creates when it starts for the first time.


YOUR SAVED GAME

There is one saved game for each of the two ways to play.

- The one of the browser is on the computer of the server, in the folder "data" next to the program.
  Whoever plays from another computer at home finds the same game.
- The one of the window is in the folder for your data:
[windows]      %APPDATA%\TheSpade Adventures     (type it into the address bar of File Explorer)
[macos]      ~/Library/Application Support/TheSpade Adventures     (in the Finder: Go, Go to Folder)
[linux]      ~/.local/share/thespade-adventures

To keep a game, copy that folder. If you delete it, you start all over.


RIGHTS

The licenses of the free parts of the game are in the folder "licenze".
