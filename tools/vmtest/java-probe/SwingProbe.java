// A maximized window with one Swing text field, for typing tests. Run it
// straight from source: javaw SwingProbe.java [area|field|pane]
import java.awt.Font;
import java.awt.Insets;
import javax.swing.JFrame;
import javax.swing.JScrollPane;
import javax.swing.JTextArea;
import javax.swing.JTextField;
import javax.swing.JTextPane;
import javax.swing.SwingUtilities;
import javax.swing.text.JTextComponent;

public class SwingProbe {
    public static void main(String[] args) {
        String kind = args.length > 0 ? args[0] : "area";
        SwingUtilities.invokeLater(() -> {
            JTextComponent text = switch (kind) {
                case "field" -> new JTextField();
                case "pane" -> new JTextPane();
                default -> new JTextArea();
            };
            text.setFont(new Font(Font.SANS_SERIF, Font.PLAIN, 24));
            // A blinking caret would show up as screen changes in latency runs.
            text.getCaret().setBlinkRate(0);
            // The latency kit looks for the text line below the window's top 40 px.
            text.setMargin(new Insets(60, 12, 12, 12));
            JFrame frame = new JFrame("swingprobe " + kind);
            frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
            frame.add(text instanceof JTextField ? text : new JScrollPane(text));
            frame.setExtendedState(JFrame.MAXIMIZED_BOTH);
            frame.setSize(1200, 800);
            frame.setVisible(true);
            text.requestFocusInWindow();
        });
    }
}
