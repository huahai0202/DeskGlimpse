// Compiled into the executable so the settings window needs no external assets.
internal sealed partial class Settings {
    const string Theme = @"
<ResourceDictionary xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
  <Style TargetType='TabControl'>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='TabControl'>
          <DockPanel>
            <Border DockPanel.Dock='Top' Background='#F7F7F7' BorderBrush='#E2E2E2' BorderThickness='0,0,0,1'>
              <StackPanel Margin='14,0,0,0' Orientation='Horizontal' IsItemsHost='True' KeyboardNavigation.DirectionalNavigation='Cycle'/>
            </Border>
            <ContentPresenter x:Name='PART_SelectedContentHost' ContentSource='SelectedContent'/>
          </DockPanel>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='TabItem'>
    <Setter Property='Foreground' Value='#595959'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='TabItem'>
          <Grid Background='Transparent' Height='44' Margin='0,0,6,0'>
            <Border x:Name='hover' Margin='1,6,1,5' CornerRadius='4'/>
            <ContentPresenter ContentSource='Header' Margin='13,0' VerticalAlignment='Center'/>
            <Border x:Name='line' VerticalAlignment='Bottom' Margin='10,0' Height='3' CornerRadius='1.5'/>
          </Grid>
          <ControlTemplate.Triggers>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='hover' Property='Background' Value='#EAEAEA'/></Trigger>
            <Trigger Property='IsSelected' Value='True'>
              <Setter Property='Foreground' Value='#111111'/>
              <Setter Property='FontWeight' Value='SemiBold'/>
              <Setter TargetName='line' Property='Background' Value='#0067C0'/>
            </Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='Button'>
    <Setter Property='Foreground' Value='#1B1B1B'/>
    <Setter Property='Background' Value='White'/>
    <Setter Property='BorderBrush' Value='#D3D3D3'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='12,4'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='Button'>
          <Grid>
            <Border CornerRadius='4' BorderThickness='{TemplateBinding BorderThickness}' BorderBrush='{TemplateBinding BorderBrush}' Background='{TemplateBinding Background}'/>
            <Border x:Name='shade' CornerRadius='4'/>
            <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center' Margin='{TemplateBinding Padding}' RecognizesAccessKey='True'/>
          </Grid>
          <ControlTemplate.Triggers>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='shade' Property='Background' Value='#0C000000'/></Trigger>
            <Trigger Property='IsPressed' Value='True'><Setter TargetName='shade' Property='Background' Value='#19000000'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='.48'/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='CheckBox'>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='CheckBox'>
          <Grid Background='Transparent' MinHeight='36'>
            <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition Width='46'/></Grid.ColumnDefinitions>
            <ContentPresenter VerticalAlignment='Center'/>
            <Border Grid.Column='1' x:Name='track' Width='38' Height='19' BorderBrush='#858585' BorderThickness='1' Background='#F7F7F7' CornerRadius='10' HorizontalAlignment='Right'>
              <Ellipse x:Name='thumb' Width='11' Height='11' Fill='#626262' HorizontalAlignment='Left' Margin='3'/>
            </Border>
          </Grid>
          <ControlTemplate.Triggers>
            <Trigger Property='IsChecked' Value='True'>
              <Setter TargetName='track' Property='Background' Value='#0067C0'/>
              <Setter TargetName='track' Property='BorderBrush' Value='#0067C0'/>
              <Setter TargetName='thumb' Property='Fill' Value='White'/>
              <Setter TargetName='thumb' Property='HorizontalAlignment' Value='Right'/>
            </Trigger>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='track' Property='Opacity' Value='.8'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='.48'/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='TextBox'>
    <Setter Property='BorderBrush' Value='#CECECE'/>
    <Setter Property='Background' Value='#FFFFFF'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='8,4'/>
    <Setter Property='MinHeight' Value='30'/>
    <Setter Property='VerticalContentAlignment' Value='Center'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='TextBox'>
          <Border x:Name='box' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='{TemplateBinding BorderThickness}' CornerRadius='4'>
            <ScrollViewer x:Name='PART_ContentHost'/>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property='IsKeyboardFocusWithin' Value='True'><Setter TargetName='box' Property='BorderBrush' Value='#0067C0'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='.48'/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='ComboBox'>
    <Setter Property='MaxDropDownHeight' Value='240'/>
    <Setter Property='MinHeight' Value='30'/>
    <Setter Property='ScrollViewer.HorizontalScrollBarVisibility' Value='Disabled'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='ComboBox'>
          <Grid>
            <ToggleButton Focusable='False' ClickMode='Press' Cursor='Hand' IsChecked='{Binding IsDropDownOpen,RelativeSource={RelativeSource TemplatedParent},Mode=TwoWay}'>
              <ToggleButton.Template>
                <ControlTemplate TargetType='ToggleButton'>
                  <Border x:Name='box' BorderBrush='#CECECE' BorderThickness='1' Background='#FFFFFF' CornerRadius='4'>
                    <Path Data='M0,0 L4,4 L8,0' Stroke='#363636' StrokeThickness='1.4' HorizontalAlignment='Right' VerticalAlignment='Center' Margin='9'/>
                  </Border>
                  <ControlTemplate.Triggers>
                    <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='box' Property='BorderBrush' Value='#777777'/></Trigger>
                    <Trigger Property='IsChecked' Value='True'><Setter TargetName='box' Property='BorderBrush' Value='#0067C0'/></Trigger>
                  </ControlTemplate.Triggers>
                </ControlTemplate>
              </ToggleButton.Template>
            </ToggleButton>
            <ContentPresenter Margin='10,3,29,3' ClipToBounds='True' VerticalAlignment='Center' IsHitTestVisible='False' Content='{TemplateBinding SelectionBoxItem}' ContentTemplate='{TemplateBinding SelectionBoxItemTemplate}'/>
            <Popup x:Name='PART_Popup' Placement='Bottom' AllowsTransparency='True' IsOpen='{TemplateBinding IsDropDownOpen}' Focusable='False'>
              <Border Margin='0,3' Background='White' CornerRadius='4' BorderBrush='#CCCCCC' BorderThickness='1' Padding='4' MinWidth='{Binding ActualWidth,RelativeSource={RelativeSource TemplatedParent}}' MaxHeight='{TemplateBinding MaxDropDownHeight}'>
                <ScrollViewer VerticalScrollBarVisibility='Auto' CanContentScroll='True'><ItemsPresenter KeyboardNavigation.DirectionalNavigation='Contained'/></ScrollViewer>
              </Border>
            </Popup>
          </Grid>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
</ResourceDictionary>";
}
